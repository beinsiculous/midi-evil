//! The Pads view's files, where files are kept elsewhere: a bank opened, a sound loaded into a
//! pad, and the selected track's loaded kit read to be edited; and a bank or a pad's sound saved,
//! which goes to its place as every made file does, in `making`, and is made here on the page.
//!
//! Nothing is locked while a file is chosen, read or written. Each command remembers the bank it
//! was given for and how often that bank and the pad had been edited, and what comes back is
//! judged by them: for another document, track or bank it is dropped, and for the same place
//! edited since it asks before it replaces anything.

use std::time::Duration;

use evil_beats::{DrumKit, DrumPad, KitPad, StrikeWav};
use evil_render::SourceKind;
use web_time::Instant;

use super::making::Stage;
use super::patch_reading::LoadedFileReading;
use super::patches::SavedPatch;
use super::*;
use crate::app::draft_loss::LosesADraft;
use crate::beats::{BankCommand, BankState};
use crate::files_elsewhere::{BANK_LIMIT_BYTES, BANK_SAMPLE_LIMIT, Inspected};
use crate::instruments::{Sound, SoundKind};
use crate::speech::pads as pads_said;

/// How long a pad's file is rendered in one frame: the page draws and plays between.
const PIECE: Duration = Duration::from_millis(25);
/// The frames rendered between two looks at the clock.
const PIECE_FRAMES: usize = 4_096;

/// Where a command's answer belongs: the bank it was given for, as it then was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BegunWith {
    document: u64,
    /// The selected drum track's instrument, to which the bank belongs.
    instrument: Option<usize>,
    bank: BankState,
}

/// What a file is read for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ReadFor {
    Bank,
    /// The pad, and how often it had been edited.
    Pad {
        slot: usize,
        edits: u64,
    },
}

impl ReadFor {
    pub(super) fn reading(self) -> Reading {
        match self {
            Self::Bank => Reading::Bank,
            Self::Pad { .. } => Reading::Sound,
        }
    }

    fn came_too_late(self, file: &str) -> String {
        match self {
            Self::Bank => pads_said::bank_came_too_late(file),
            Self::Pad { .. } => pads_said::sound_came_too_late(file),
        }
    }
}

/// What was read, not yet in the view.
enum ReadHere {
    Bank(Box<DrumKit>),
    Pad(DrumPad),
}

enum ReadStage {
    Reading {
        file: HeldFile,
        handle: Box<dyn ReadHandle>,
        since: Instant,
    },
    /// The place was edited meanwhile, and the question whether to replace it is open.
    AskingAgain(ReadHere),
}

/// A file read for the Pads view, from its pick's answer until it is in the view or dropped.
pub(in crate::app) struct ReadingForPads {
    name: String,
    read_for: ReadFor,
    begun: BegunWith,
    stage: ReadStage,
}

impl ReadingForPads {
    pub(super) fn refusal(&self) -> String {
        self.read_for.reading().still_reading(&self.name)
    }
}

/// What the Pads and Synth views make on the page, for a place asked for as any made file's is.
pub(super) enum MadeHere {
    Patch(Box<SavedPatch>),
    Bank {
        begun: BegunWith,
        /// The kit its instrument named then: a link never replaces one chosen since.
        named_then: Option<String>,
        /// An undo took its instrument away, and another has its number since.
        instrument_replaced: bool,
        kit: Box<DrumKit>,
    },
    Pad {
        slot: usize,
        name: String,
        strike: Option<Box<StrikeWav>>,
    },
}

/// The bank shown for a track whose kit is a loaded file: the file it was read from, and the
/// reading while it goes on.
#[derive(Default)]
pub(in crate::app) struct LoadedKit {
    /// The held file the track's kit was, when the view last looked; none where none was loaded.
    file: Option<u64>,
    reading: Option<LoadedFileReading>,
    /// The bank as it was read or written, and of which file and instrument: shown again without
    /// another read while nothing of that has changed.
    in_hand: Option<(u64, Option<usize>, BankState)>,
}

impl LoadedKit {
    #[cfg(test)]
    pub(in crate::app) fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    pub(in crate::app) fn stop_reading(&mut self) {
        self.reading = None;
    }
}

impl StudioApp {
    fn begun_now(&self) -> BegunWith {
        BegunWith {
            document: self.document,
            instrument: self.drafts.kit_owner(),
            bank: self.beats.state(),
        }
    }

    /// Whether the bank a command was given for is the one in the view now, edited or not.
    fn still_shown(&self, begun: BegunWith) -> bool {
        if self.files_broken(Broken::PutInWhateverBankIsShown) {
            return true;
        }
        let now = self.begun_now();
        now.document == begun.document
            && now.instrument == begun.instrument
            && now.bank.bank == begun.bank.bank
    }

    /// One of the Pads view's commands on files or on the whole bank.
    pub(in crate::app) fn bank_command(&mut self, command: BankCommand) {
        if command == BankCommand::Save {
            self.save_beats_bank();
            return;
        }
        if self.question_holds_the_application() {
            return;
        }
        match command {
            BankCommand::New | BankCommand::LabKit => self.replace_the_bank(command),
            BankCommand::Open => self.open_a_bank(),
            BankCommand::LoadPad => self.load_a_pad(),
            BankCommand::SavePad => self.save_the_pad(),
            BankCommand::LoadFiles => self.load_sound_files(),
            BankCommand::Save => {}
        }
    }

    pub(in crate::app) fn replace_the_bank(&mut self, command: BankCommand) {
        let loses = match command {
            BankCommand::LabKit => LosesADraft::LabKit,
            _ => LosesADraft::NewBank,
        };
        if !self.may_lose_a_draft(loses) {
            return;
        }
        self.kit_loaded.reading = None;
        let said = match command {
            BankCommand::LabKit => self.beats.lab_kit(),
            _ => self.beats.new_bank(),
        };
        self.report(said);
    }

    /// Open bank: the question over unsaved changes, then a pick.
    pub(in crate::app) fn open_a_bank(&mut self) {
        if self.refused_by_an_operation() || !self.may_lose_a_draft(LosesADraft::OpenBank) {
            return;
        }
        self.pick_for_the_pads(ReadFor::Bank);
    }

    fn load_a_pad(&mut self) {
        if self.refused_by_an_operation() {
            return;
        }
        let (slot, _) = self.beats.chosen_pad();
        self.pick_for_the_pads(ReadFor::Pad {
            slot,
            edits: self.beats.pad_edits(slot),
        });
    }

    pub(super) fn refused_by_an_operation(&mut self) -> bool {
        let Some(operation) = &self.files.operation else {
            return false;
        };
        let sentence = operation.refusal();
        self.report(sentence);
        true
    }

    fn pick_for_the_pads(&mut self, read_for: ReadFor) {
        self.beats.stop();
        let begun = self.begun_now();
        self.files.pick = None;
        let kind = kind_of(read_for.reading());
        self.files.pick = Some((
            Picking::ForPads(read_for, begun),
            self.files.seam.pick(kind),
        ));
    }

    /// The pick answered: a file is refused unread by its name or its size, dropped where its bank
    /// is no longer shown, and otherwise read.
    pub(super) fn picked_for_the_pads(
        &mut self,
        read_for: ReadFor,
        begun: BegunWith,
        file: HeldFile,
    ) {
        let reading = read_for.reading();
        let refusal = if let Some(operation) = &self.files.operation {
            Some(operation.refusal())
        } else if !self.still_shown(begun) {
            Some(read_for.came_too_late(&file.name))
        } else if !kind_of(reading).names(&file.name) {
            Some(match read_for {
                ReadFor::Bank => pads_said::not_a_bank(&file.name),
                ReadFor::Pad { .. } => pads_said::not_a_sound(&file.name),
            })
        } else {
            let limit_bytes = limit_of(reading);
            (file.size > limit_bytes && !self.files_broken(Broken::BankLimitsSkipped))
                .then(|| reading.too_large(&file.name, limit_bytes))
        };
        if let Some(refusal) = refusal {
            self.report(refusal);
            self.files.seam.let_go(file);
            return;
        }
        // One byte more, so that a file that grew is told from one that did not.
        let handle = self.files.seam.read(&file, file.size + 1);
        self.report(reading.reading(&file.name));
        self.files.operation = Some(Operation::ForPads(ReadingForPads {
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

    pub(super) fn poll_reading_for_the_pads(&mut self) {
        let deadline = self.files.deadline;
        let Some(Operation::ForPads(under_way)) = &mut self.files.operation else {
            return;
        };
        let ReadStage::Reading { handle, since, .. } = &mut under_way.stage else {
            return;
        };
        let answer = handle.answer();
        if answer.is_none() && since.elapsed() < deadline {
            return;
        }
        let Some(Operation::ForPads(ReadingForPads {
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
        let read = read.and_then(|bytes| {
            if self.still_shown(begun) {
                self.read_here(read_for, &name, &bytes)
            } else {
                Err(read_for.came_too_late(&name))
            }
        });
        match read {
            Err(sentence) => {
                self.report(sentence);
                self.after_an_operation();
            }
            Ok(read) => self.put_or_ask(name, read_for, begun, read),
        }
    }

    fn read_here(&self, read_for: ReadFor, name: &str, bytes: &[u8]) -> Result<ReadHere, String> {
        match read_for {
            ReadFor::Bank => self
                .bank_of(name, bytes)
                .map(|kit| ReadHere::Bank(Box::new(kit))),
            ReadFor::Pad { slot, .. } => {
                let room = if self.files_broken(Broken::PadsSoundUncounted) {
                    usize::MAX
                } else {
                    self.beats.room_for(slot, BANK_SAMPLE_LIMIT)
                };
                DrumPad::from_audio_bytes_within(name, bytes, room)
                    .map(ReadHere::Pad)
                    .map_err(|error| match error {
                        evil_beats::Error::TooManySamples { .. } => {
                            pads_said::no_room_for(name, room, BANK_SAMPLE_LIMIT)
                        }
                        error => Reading::Sound.could_not(name, &error.to_string()),
                    })
            }
        }
    }

    fn bank_of(&self, name: &str, bytes: &[u8]) -> Result<DrumKit, String> {
        DrumKit::from_bytes_within(bytes, self.bank_sample_limit())
            .map_err(|error| bank_refused(name, &error))
    }

    fn bank_sample_limit(&self) -> usize {
        if self.files_broken(Broken::BankLimitsSkipped) {
            usize::MAX
        } else {
            BANK_SAMPLE_LIMIT
        }
    }

    /// Puts what was read in its place, or asks first where that was edited since.
    fn put_or_ask(&mut self, name: String, read_for: ReadFor, begun: BegunWith, read: ReadHere) {
        let (edited, question) = match read_for {
            ReadFor::Bank => (
                self.beats.state() != begun.bank,
                pads_said::bank_changed_meanwhile(&name),
            ),
            ReadFor::Pad { slot, edits } => (
                self.beats.pad_edits(slot) != edits,
                pads_said::pad_changed_meanwhile(slot),
            ),
        };
        if !edited || self.files_broken(Broken::PutWithoutLookingAgain) {
            self.put_in_the_pads(&name, read_for, read);
            self.after_an_operation();
            return;
        }
        self.beats.stop();
        self.files.operation = Some(Operation::ForPads(ReadingForPads {
            name,
            read_for,
            begun,
            stage: ReadStage::AskingAgain(read),
        }));
        self.ask(
            Asking::ReplaceWhatChanged,
            pads_said::CHANGED_MEANWHILE_TITLE,
            question,
        );
    }

    fn put_in_the_pads(&mut self, name: &str, read_for: ReadFor, read: ReadHere) {
        let said = match (read_for, read) {
            (ReadFor::Pad { slot, .. }, ReadHere::Pad(voice)) => self.beats.load_into(slot, voice),
            (_, ReadHere::Bank(kit)) => self.beats.open_bank(*kit, PathBuf::from(name)),
            (ReadFor::Bank, ReadHere::Pad(_)) => return,
        };
        self.report(said);
    }

    /// The answer about a place edited while its file was read.
    pub(in crate::app) fn replace_what_changed_answered(&mut self, reply: Reply) {
        if self.replace_in_the_draft_answered(reply) {
            return;
        }
        let Some(Operation::ForPads(ReadingForPads {
            name,
            read_for,
            stage: ReadStage::AskingAgain(read),
            ..
        })) = self.files.operation.take()
        else {
            return;
        };
        match (reply, read_for) {
            (Reply::Yes, _) => self.put_in_the_pads(&name, read_for, read),
            (Reply::No, ReadFor::Bank) => self.report(pads_said::KEPT_THE_BANK),
            (Reply::No, ReadFor::Pad { slot, .. }) => {
                let pad = self.beats.pad_in(slot);
                let kept =
                    pads_said::kept_the_pad(slot, pad.map_or("", |pad| pad.voice.name.as_str()));
                self.report(kept);
            }
        }
        self.after_an_operation();
    }

    /// Save bank: the bank as it is now, to a place asked for in this frame.
    pub(in crate::app) fn save_the_bank_elsewhere(&mut self) {
        if self.question_holds_the_application() {
            return;
        }
        if let Some(why) = self.beats.why_none() {
            let why = why.to_owned();
            self.report(why);
            return;
        }
        if self.refused_by_an_operation() {
            return;
        }
        self.beats.stop();
        let name = last_component(&self.beats.offered_name()).to_owned();
        // An instrument added in this frame is not one that comes after the save.
        self.record_pending_edit();
        let begun = self.begun_now();
        let named_then = begun
            .instrument
            .and_then(|index| self.sound_named_by(index, SourceKind::Kit))
            .map(str::to_owned);
        let made_here = MadeHere::Bank {
            begun,
            named_then,
            instrument_replaced: false,
            kit: Box::new(self.beats.bank()),
        };
        self.place_a_file_made_here(FileToMake::Bank, name, made_here);
    }

    /// The sound of `kind` an instrument names.
    pub(super) fn sound_named_by(&self, instrument: usize, kind: SourceKind) -> Option<&str> {
        let source = &self.project.instruments.get(instrument)?.source;
        let (names, reference) = evil_render::instrument_reference(source);
        (names == kind).then_some(reference)
    }

    /// An edit, and not an undo or a redo, was made of a project that had `before` instruments.
    /// Only an undo takes an instrument away, so one added under the number of the bank or the
    /// patch being saved is another instrument.
    pub(in crate::app) fn instruments_were_added_after(&mut self, before: usize) {
        let now = self.project.instruments.len();
        match self
            .making_mut()
            .and_then(|making| making.made_here.as_mut())
        {
            Some(MadeHere::Bank {
                begun,
                instrument_replaced,
                ..
            }) if begun
                .instrument
                .is_some_and(|index| (before..now).contains(&index)) =>
            {
                *instrument_replaced = true;
            }
            Some(MadeHere::Patch(saved)) => saved.instruments_were_added(before, now),
            _ => {}
        }
    }

    /// Save WAV: one strike of the chosen pad as it is now, refused before a place is asked for
    /// where there is nothing to render.
    fn save_the_pad(&mut self) {
        if self.refused_by_an_operation() {
            return;
        }
        self.beats.stop();
        let (slot, pad) = self.beats.chosen_pad();
        let made = match pad {
            None => Err(pads_said::pad_is_empty(slot)),
            Some(pad) => a_strike(slot, pad),
        };
        match made {
            Err(sentence) => self.report(sentence),
            Ok(made) => {
                let MadeHere::Pad { name, .. } = &made else {
                    return;
                };
                let name = crate::files_elsewhere::pad_file_name(name);
                self.place_a_file_made_here(FileToMake::PadWav, name, made);
            }
        }
    }

    /// The place is known: a bank or a patch is written, after the question where its name is other
    /// tracks' sound, and a pad's strike begins to be rendered.
    pub(super) fn a_place_for_what_is_made_here(&mut self) {
        let document = self.document;
        let Some(making) = self.making_mut() else {
            return;
        };
        let name = making.name.clone();
        match &mut making.made_here {
            Some(MadeHere::Pad { strike, .. }) => {
                if let Some(strike) = strike.take() {
                    making.stage = Stage::InPieces(strike);
                    self.request_frame();
                }
            }
            Some(MadeHere::Bank { begun, .. }) => {
                let own = (begun.document == document)
                    .then_some(begun.instrument)
                    .flatten();
                self.write_unless_others_use_it(SourceKind::Kit, &name, own);
            }
            Some(MadeHere::Patch(saved)) => {
                let own = saved.own_instrument(document);
                self.write_unless_others_use_it(SourceKind::Patch, &name, own);
            }
            None => {}
        }
    }

    /// Writes the bank or the patch, or asks first where tracks but those of its `own` instrument
    /// play the loaded file it would replace.
    fn write_unless_others_use_it(&mut self, kind: SourceKind, name: &str, own: Option<usize>) {
        let others = self.others_with_the_sound(kind, name, own);
        if others.is_empty() || self.files_broken(Broken::KitReplacedForOthersUnasked) {
            self.write_the_bank_or_the_patch();
            return;
        }
        let others: Vec<&str> = others.iter().map(String::as_str).collect();
        let (title, question) = match kind {
            SourceKind::Kit => (
                pads_said::KIT_IN_USE_TITLE,
                pads_said::also_the_kit_of(name, &others),
            ),
            SourceKind::Patch => (
                crate::speech::synth::SOUND_IN_USE_TITLE,
                crate::speech::synth::also_the_sound_of(name, &others),
            ),
        };
        if let Some(making) = self.making_mut() {
            making.stage = Stage::AskingTheName;
        }
        self.ask(Asking::ReplaceTheSoundOfOthers, title, question);
    }

    fn write_the_bank_or_the_patch(&mut self) {
        let is_a_patch = self
            .making_mut()
            .is_some_and(|making| matches!(making.made_here, Some(MadeHere::Patch(_))));
        if is_a_patch {
            self.write_the_patch();
        } else {
            self.write_the_bank();
        }
    }

    /// The tracks, but those of the `own` instrument, whose sound is the loaded file `name`.
    fn others_with_the_sound(
        &self,
        kind: SourceKind,
        name: &str,
        own: Option<usize>,
    ) -> Vec<String> {
        self.project
            .tracks
            .iter()
            .filter(|track| Some(track.instrument) != own)
            .filter(|track| {
                self.sound_named_by(track.instrument, kind)
                    .is_some_and(|reference| names_the_file(kind, reference, name))
            })
            .map(|track| track.name.clone())
            .collect()
    }

    pub(in crate::app) fn sound_of_others_answered(&mut self, reply: Reply) {
        let is_a_patch = self
            .making_mut()
            .is_some_and(|making| matches!(making.made_here, Some(MadeHere::Patch(_))));
        match reply {
            Reply::Yes => self.write_the_bank_or_the_patch(),
            Reply::No if is_a_patch => {
                let kept = crate::speech::synth::DUPLICATE_THE_PATCH;
                self.end_the_made_file(kept.to_owned(), true);
            }
            Reply::No => {
                self.end_the_made_file(pads_said::NAME_THE_BANK.to_owned(), true);
                self.beats.focus_the_name();
                // The name takes the focus, and not the button that asked.
                self.focus_after_question = None;
            }
        }
    }

    /// The bank's text, held as a picked file is, so that what is written and what is loaded for
    /// the visit are the same bytes.
    fn write_the_bank(&mut self) {
        let Some(making) = self.making_mut() else {
            return;
        };
        let Some(MadeHere::Bank { kit, .. }) = &making.made_here else {
            return;
        };
        let name = making.name.clone();
        match kit.to_json() {
            Ok(text) => self.write_what_was_made(text.into_bytes()),
            Err(error) => {
                self.end_the_made_file(said::could_not_save(&name, &error.to_string()), true);
            }
        }
    }

    pub(super) fn write_what_was_made(&mut self, bytes: Vec<u8>) {
        let Some(name) = self.making_mut().map(|making| making.name.clone()) else {
            return;
        };
        let file = self.files.seam.hold(&name, bytes);
        if let Some(making) = self.making_mut() {
            making.write(file);
        }
        self.report(said::saving(&name));
    }

    /// Renders the pad's file for a while, and gives it to its place once it is whole. Leaving the
    /// view or the document drops it.
    pub(super) fn render_a_piece_of_the_pad(&mut self) {
        if self.view() != View::Pads {
            self.end_the_made_file(pads_said::PAD_NOT_MADE.to_owned(), true);
            return;
        }
        let begun = Instant::now();
        let Some(making) = self.making_mut() else {
            return;
        };
        let Stage::InPieces(strike) = &mut making.stage else {
            return;
        };
        while strike.render(PIECE_FRAMES) {
            if begun.elapsed() >= PIECE {
                self.request_frame();
                return;
            }
        }
        if let Stage::InPieces(strike) = std::mem::replace(&mut making.stage, Stage::AskingReplace)
        {
            self.write_what_was_made(strike.finish());
        }
    }

    /// A file of the pads was written, or handed to the browser to download.
    pub(super) fn a_file_made_here_is_written(&mut self, file_name: String, downloaded: bool) {
        let Some(making) = self.making_mut() else {
            return;
        };
        making.name = file_name.clone();
        match &making.made_here {
            Some(MadeHere::Pad { slot, name, .. }) => {
                let sentence = if downloaded {
                    pads_said::pad_downloading(*slot, name, &file_name)
                } else {
                    pads_said::pad_saved(*slot, name, Path::new(&file_name))
                };
                self.end_the_made_file(sentence, false);
            }
            Some(MadeHere::Bank { .. } | MadeHere::Patch(_)) if downloaded => {
                making.stage = Stage::AskingKept;
                self.ask(
                    Asking::WasTheDownloadKept,
                    said::KEPT_TITLE,
                    said::was_it_kept(&file_name),
                );
            }
            _ => self.inspect_what_was_made_here(),
        }
    }

    pub(super) fn what_was_made_here_was_kept(&mut self, reply: Reply) {
        match reply {
            Reply::Yes => self.inspect_what_was_made_here(),
            Reply::No => {
                let Some(name) = self.making_mut().map(|making| making.name.clone()) else {
                    return;
                };
                self.end_the_made_file(said::not_marked_saved(&name), false);
            }
        }
    }

    /// The saved bank or patch inspected as a loaded file is, for what a render needs to know of
    /// it. A patch's draft is saved already, whatever the inspection finds.
    fn inspect_what_was_made_here(&mut self) {
        self.the_patch_is_written();
        let Some(making) = self.making_mut() else {
            return;
        };
        let name = making.name.clone();
        let kind = match making.made_here {
            Some(MadeHere::Patch(_)) => SourceKind::Patch,
            _ => SourceKind::Kit,
        };
        let Some(file) = &mut making.file else {
            return;
        };
        file.name = name;
        let file = file.clone();
        let handle = self.files.seam.inspect(&file, kind);
        if let Some(making) = self.making_mut() {
            making.stage = Stage::Inspecting {
                handle,
                since: Instant::now(),
            };
        }
        self.request_frame();
    }

    /// The saved bank, inspected, among the visit's loaded sounds, and linked to the instrument it
    /// was begun for, if that is still there and still names the kit it did. The bank is saved if
    /// it was not edited since, wherever it is by now.
    pub(super) fn what_was_made_here_is_inspected(&mut self, answer: Result<Inspected, String>) {
        // What this frame did to the instruments is known before the link is judged.
        self.record_pending_edit();
        let Some(making) = self.making_mut() else {
            return;
        };
        let name = making.name.clone();
        if let Some(MadeHere::Patch(_)) = making.made_here {
            if let (Some(file), Some(MadeHere::Patch(saved))) =
                (making.file.take(), making.made_here.take())
            {
                self.the_saved_patch_is_inspected(*saved, file, answer);
            }
            return;
        }
        let (
            Some(file),
            Some(MadeHere::Bank {
                begun,
                named_then,
                instrument_replaced,
                kit,
            }),
        ) = (making.file.take(), making.made_here.take())
        else {
            return;
        };
        self.beats.bank_written(begun.bank, &name, &kit.name);
        self.drafts.bank_written(begun.bank, &name, &kit.name);
        let inspected = match answer {
            Ok(inspected) => inspected,
            Err(cause) => {
                self.files.seam.let_go(file);
                let sentence = pads_said::bank_saved_not_linked(Path::new(&name), &cause);
                self.end_the_made_file(sentence, false);
                return;
            }
        };
        let number = file.number;
        self.sounds.remember(Sound {
            name: inspected.name.clone(),
            reference: name.clone(),
            kind: SoundKind::Kit,
            user: true,
        });
        if let Some(replaced) = self.files.loaded.insert(SourceKind::Kit, file, inspected) {
            self.let_go_unloaded(replaced);
        }
        let linked = if instrument_replaced {
            Linked::TrackGone
        } else {
            self.link_the_saved_bank(begun, named_then.as_deref(), &name, number)
        };
        let sentence = match linked {
            Linked::Yes => {
                let edited_since = self
                    .unsaved_banks()
                    .iter()
                    .any(|unsaved| unsaved.bank == begun.bank.bank);
                pads_said::bank_saved_here(&name, edited_since)
            }
            Linked::NoTrack => pads_said::bank_saved(Path::new(&name), None),
            Linked::TrackGone => pads_said::bank_saved_track_gone(&name),
            Linked::AnotherSound => pads_said::bank_saved_another_sound(&name),
        };
        self.end_the_made_file(sentence, false);
    }

    fn link_the_saved_bank(
        &mut self,
        begun: BegunWith,
        named_then: Option<&str>,
        name: &str,
        number: u64,
    ) -> Linked {
        let to_the_selected = self.files_broken(Broken::BankLinkedToTheSelected);
        let instrument = if to_the_selected {
            self.drafts.kit_owner()
        } else {
            begun.instrument
        };
        let index = match self.instrument_to_link(
            SourceKind::Kit,
            begun.document,
            instrument,
            // The gate's control links whatever the instrument names by now.
            if to_the_selected {
                instrument.and_then(|index| self.sound_named_by(index, SourceKind::Kit))
            } else {
                named_then
            },
            name,
        ) {
            Ok(index) => index,
            Err(why) => return why,
        };
        let Some(Instrument {
            source: InstrumentSource::DrumKit { kit, .. },
            ..
        }) = self.project.instruments.get_mut(index)
        else {
            return Linked::TrackGone;
        };
        // A reference the file already satisfies is kept, so a project keeps naming its folder.
        if last_component(kit) != name {
            name.clone_into(kit);
            self.dirty = true;
        }
        let reference = kit.clone();
        let is_this_bank = self.beats.state().bank == begun.bank.bank;
        if self.drafts.kit_owner() == Some(index)
            && self.beats.why_none().is_none()
            && (is_this_bank || !self.beats.gives_way())
        {
            // What the view shows is this file, or a bank begun since, and is not read again. The
            // track's kit as it was before, or a bank let go of, gives way to this file.
            self.beats_binding = Some((self.roll.selected_track, reference));
            self.kit_loaded = LoadedKit {
                file: Some(number),
                reading: None,
                in_hand: is_this_bank.then_some((number, Some(index), begun.bank)),
            };
        }
        Linked::Yes
    }

    /// The instrument a saved file is linked to: the one it was begun for, where a track of the same
    /// document still plays it and it still names what it did, or this very file.
    pub(super) fn instrument_to_link(
        &self,
        kind: SourceKind,
        document: u64,
        instrument: Option<usize>,
        named_then: Option<&str>,
        name: &str,
    ) -> Result<usize, Linked> {
        let index = instrument.ok_or(Linked::NoTrack)?;
        let played = self
            .project
            .tracks
            .iter()
            .any(|track| track.instrument == index);
        if document != self.document || !played {
            return Err(Linked::TrackGone);
        }
        let names_now = self.sound_named_by(index, kind).ok_or(Linked::TrackGone)?;
        // One chosen since that names this very file plays it already.
        if named_then != Some(names_now) && !names_the_file(kind, names_now, name) {
            return Err(Linked::AnotherSound);
        }
        Ok(index)
    }

    /// The bank of a drum track whose kit is a file: read from what the visit loaded, and none
    /// shown while it is read or where it is not loaded. Asked each time the view is drawn.
    pub(in crate::app) fn show_the_loaded_kit(&mut self, binding: (usize, String)) {
        let (track_index, reference) = binding.clone();
        let file = self
            .files
            .loaded
            .satisfying(SourceKind::Kit, &reference)
            .map(|loaded| loaded.held.clone());
        let number = file.as_ref().map(|file| file.number);
        let as_before =
            self.beats_binding.as_ref() == Some(&binding) && self.kit_loaded.file == number;
        if !as_before && !self.beats.has_unsaved_changes() {
            self.beats_binding = Some(binding);
            self.kit_loaded.file = number;
            self.take_up_the_loaded_kit(track_index, last_component(&reference), file);
        }
        self.poll_the_loaded_kit(track_index, last_component(&reference));
    }

    fn take_up_the_loaded_kit(&mut self, track_index: usize, name: &str, file: Option<HeldFile>) {
        self.kit_loaded.reading = None;
        let shown = |file: &HeldFile| {
            let now = (file.number, self.drafts.kit_owner(), self.beats.state());
            self.kit_loaded.in_hand == Some(now)
        };
        let why = match file {
            Some(file) if shown(&file) => {
                self.beats.relink_track(track_index);
                return;
            }
            None if self.files_broken(Broken::AnotherTracksBankShown) => return,
            None => pads_said::bank_not_loaded(name),
            Some(file) if file.size > BANK_LIMIT_BYTES => {
                pads_said::bank_not_shown(&Reading::Bank.too_large(name, BANK_LIMIT_BYTES))
            }
            Some(file) => {
                self.kit_loaded.reading = Some(LoadedFileReading::begin(&mut self.files, file));
                pads_said::loading_the_bank(name)
            }
        };
        self.beats.show_none(why.clone(), track_index);
        self.report(why);
    }

    fn poll_the_loaded_kit(&mut self, track_index: usize, name: &str) {
        let Some(answer) = self
            .kit_loaded
            .reading
            .as_mut()
            .and_then(LoadedFileReading::answer)
        else {
            return;
        };
        self.kit_loaded.reading = None;
        let read = answer
            .ok_or_else(|| crate::speech::sounds::loaded_file_unread(name))
            .and_then(|bytes| {
                DrumKit::from_bytes_within(&bytes, self.bank_sample_limit())
                    .map_err(|error| loaded_bank_refused(name, &error))
            });
        match read {
            Ok(kit) => {
                self.beats
                    .load_instrument(kit, Some(PathBuf::from(name)), track_index);
                self.kit_loaded.in_hand = self
                    .kit_loaded
                    .file
                    .map(|number| (number, self.drafts.kit_owner(), self.beats.state()));
                self.status = format!("Pads linked to song track {:02}", track_index + 1);
            }
            Err(why) => {
                self.beats.show_none(why.clone(), track_index);
                self.report(why);
            }
        }
    }

    /// No drum track is selected: a track's missing bank is no longer what the view is about.
    pub(in crate::app) fn no_track_for_the_pads(&mut self) {
        if self.beats.why_none().is_some() {
            self.beats.new_bank();
            self.beats.clear_instrument_link();
            self.beats_binding = None;
            self.kit_loaded = LoadedKit::default();
        }
    }
}

pub(super) enum Linked {
    Yes,
    /// The bank was begun for no drum track.
    NoTrack,
    TrackGone,
    /// Its instrument names another sound than when the save was begun.
    AnotherSound,
}

/// Whether a reference is to the loaded file `name`: a built-in sound has no file.
fn names_the_file(kind: SourceKind, reference: &str, name: &str) -> bool {
    !is_built_in(kind, reference) && last_component(reference) == name
}

fn a_strike(slot: usize, pad: &KitPad) -> Result<MadeHere, String> {
    let name = pad.voice.name.clone();
    match StrikeWav::new(pad) {
        Ok(strike) => Ok(MadeHere::Pad {
            slot,
            name,
            strike: Some(Box::new(strike)),
        }),
        Err(error) => Err(pads_said::pad_not_saved(slot, &name, &error.to_string())),
    }
}

/// The bytes read, if they are the whole of the file picked.
pub(super) fn whole(
    reading: Reading,
    answer: ReadAnswer,
    name: &str,
    reported_size: u64,
) -> Result<Vec<u8>, String> {
    match answer {
        ReadAnswer::Failed(cause) => Err(reading.could_not(name, &cause)),
        ReadAnswer::Read(bytes) if bytes.len() as u64 != reported_size => {
            Err(reading.changed_while_reading(name))
        }
        ReadAnswer::Read(bytes) => Ok(bytes),
    }
}

/// The same refusal for a track's own kit, which a song still plays however many samples it holds.
fn loaded_bank_refused(name: &str, error: &evil_beats::Error) -> String {
    let refused = bank_refused(name, error);
    if matches!(error, evil_beats::Error::TooManySamples { .. }) {
        pads_said::bank_not_shown(&refused)
    } else {
        refused
    }
}

fn bank_refused(name: &str, error: &evil_beats::Error) -> String {
    match error {
        evil_beats::Error::TooManySamples { limit } => pads_said::too_many_samples(name, *limit),
        error => Reading::Bank.could_not(name, &error.to_string()),
    }
}
