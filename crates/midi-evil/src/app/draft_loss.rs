//! The question before a command that would lose an unsaved synth patch or drum bank, where the
//! application asks its own: the command waits for the answer, is given again on Yes, and on No
//! says what was kept.

use super::question::{Asking, Reply};
use super::*;
use crate::beats::BankCommand;
use crate::instruments::Sound;
use crate::speech::drafts as said;
use crate::speech::drafts::Unsaved;

/// Each command that can lose an unsaved draft, as it is given again once it may.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum LosesADraft {
    NewBank,
    LabKit,
    OpenBank,
    NewPatch,
    OpenPatch,
    Undo,
    Redo,
    DeleteTrack,
    AssignSound(Sound),
    CycleSound { backwards: bool },
}

impl LosesADraft {
    fn question(&self, unsaved: Unsaved) -> String {
        match self {
            Self::NewBank | Self::LabKit | Self::OpenBank | Self::NewPatch | Self::OpenPatch => {
                said::replace(unsaved)
            }
            Self::Undo | Self::Redo => said::discard_for_history(unsaved),
            Self::DeleteTrack => said::discard_with_its_track(unsaved),
            Self::AssignSound(_) | Self::CycleSound { .. } => said::discard_for_a_sound(unsaved),
        }
    }

    fn kept(&self, unsaved: Unsaved) -> String {
        match self {
            Self::NewBank | Self::LabKit | Self::OpenBank | Self::NewPatch | Self::OpenPatch => {
                said::kept(unsaved)
            }
            Self::Undo => said::kept_nothing_undone(unsaved),
            Self::Redo => said::kept_nothing_redone(unsaved),
            Self::DeleteTrack => said::kept_the_track(unsaved),
            Self::AssignSound(_) | Self::CycleSound { .. } => said::kept_the_sound(unsaved),
        }
    }
}

/// The command a question is open about, what it would lose, and whether its Yes is being carried
/// out.
#[derive(Default)]
pub(super) struct DraftLoss {
    waiting: Option<(LosesADraft, Unsaved)>,
    allowed: bool,
}

impl StudioApp {
    /// What `command` would lose that is not saved.
    fn lost_by(&self, command: &LosesADraft) -> Option<Unsaved> {
        let bank = self.beats.has_unsaved_changes();
        let patch = self.has_a_synth_draft();
        let (patch, bank) = match command {
            LosesADraft::NewBank | LosesADraft::LabKit | LosesADraft::OpenBank => (false, bank),
            LosesADraft::NewPatch | LosesADraft::OpenPatch => (patch, false),
            // The history replaces every instrument, and what is kept for other tracks with it.
            LosesADraft::Undo | LosesADraft::Redo => {
                (self.has_synth_drafts(), self.has_unsaved_banks())
            }
            LosesADraft::DeleteTrack
            | LosesADraft::AssignSound(_)
            | LosesADraft::CycleSound { .. } => (patch, bank),
        };
        match (patch, bank) {
            (false, false) => None,
            (true, false) => Some(Unsaved::Patch),
            (false, true) => Some(Unsaved::Bank),
            (true, true) => Some(Unsaved::PatchAndBank),
        }
    }

    /// Whether `command` may go on: nothing unsaved would be lost by it, or it was allowed to.
    /// Otherwise the question is open, and its Yes gives the command again.
    pub(super) fn may_lose_a_draft(&mut self, command: LosesADraft) -> bool {
        let Some(unsaved) = self.lost_by(&command) else {
            return true;
        };
        if self.draft_loss.allowed
            || self.files_broken(super::files_elsewhere::Broken::BankReplacedWithoutAsking)
        {
            return true;
        }
        if self.question_is_open() {
            return false;
        }
        self.stop_keyboard();
        self.beats.stop();
        let question = command.question(unsaved);
        self.draft_loss.waiting = Some((command, unsaved));
        self.ask(Asking::LoseADraft, said::title(unsaved), question);
        false
    }

    pub(super) fn draft_loss_answered(&mut self, reply: Reply) {
        let Some((command, unsaved)) = self.draft_loss.waiting.take() else {
            return;
        };
        if reply == Reply::No {
            self.report(command.kept(unsaved));
            return;
        }
        self.draft_loss.allowed = true;
        match command {
            LosesADraft::NewBank => self.replace_the_bank(BankCommand::New),
            LosesADraft::LabKit => self.replace_the_bank(BankCommand::LabKit),
            LosesADraft::OpenBank => self.open_a_bank(),
            LosesADraft::NewPatch => self.new_patch_elsewhere(),
            LosesADraft::OpenPatch => self.open_a_patch_elsewhere(),
            LosesADraft::Undo => self.undo(),
            LosesADraft::Redo => self.redo(),
            LosesADraft::DeleteTrack => self.remove_selected_track(),
            LosesADraft::AssignSound(sound) => self.assign_the_sound_chosen(sound),
            LosesADraft::CycleSound { backwards } => self.cycle_sound(backwards),
        }
        self.draft_loss.allowed = false;
    }
}
