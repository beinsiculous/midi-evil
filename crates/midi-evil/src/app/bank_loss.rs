//! The question before a command that would lose an unsaved drum bank, where the application asks
//! its own: the command waits for the answer, is given again on Yes, and on No says what was kept.

use super::question::{Asking, Reply};
use super::*;
use crate::beats::BankCommand;
use crate::instruments::Sound;
use crate::speech::pads as said;

/// Each command that can lose an unsaved bank, as it is given again once it may.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum LosesTheBank {
    NewBank,
    LabKit,
    OpenBank,
    Undo,
    Redo,
    DeleteTrack,
    AssignSound(Sound),
    CycleSound { backwards: bool },
}

impl LosesTheBank {
    fn question(&self) -> &'static str {
        match self {
            Self::NewBank | Self::LabKit | Self::OpenBank => said::REPLACE_UNSAVED_BANK,
            Self::Undo | Self::Redo => said::DISCARD_BANKS_FOR_HISTORY,
            Self::DeleteTrack => said::DISCARD_BANK_WITH_ITS_TRACK,
            Self::AssignSound(_) | Self::CycleSound { .. } => said::DISCARD_BANK_FOR_A_SOUND,
        }
    }

    fn kept(&self) -> &'static str {
        match self {
            Self::NewBank | Self::LabKit | Self::OpenBank => said::KEPT_THE_BANK,
            Self::Undo => said::KEPT_NOTHING_UNDONE,
            Self::Redo => said::KEPT_NOTHING_REDONE,
            Self::DeleteTrack => said::KEPT_THE_TRACK,
            Self::AssignSound(_) | Self::CycleSound { .. } => said::KEPT_THE_SOUND,
        }
    }
}

/// The command a question is open about, and whether its Yes is being carried out.
#[derive(Default)]
pub(super) struct BankLoss {
    waiting: Option<LosesTheBank>,
    allowed: bool,
}

impl StudioApp {
    /// Whether `command` may go on: nothing unsaved would be lost by it, or it was allowed to.
    /// Otherwise the question is open, and its Yes gives the command again.
    pub(super) fn may_lose_the_bank(&mut self, command: LosesTheBank) -> bool {
        let loses = match command {
            // The history replaces every instrument, and the banks kept for other tracks with it.
            LosesTheBank::Undo | LosesTheBank::Redo => self.has_sound_drafts(),
            _ => self.beats.has_unsaved_changes(),
        };
        if !loses
            || self.bank_loss.allowed
            || self.files_broken(super::files_elsewhere::Broken::BankReplacedWithoutAsking)
        {
            return true;
        }
        if self.question_is_open() {
            return false;
        }
        self.stop_keyboard();
        self.beats.stop();
        let question = command.question();
        self.bank_loss.waiting = Some(command);
        self.ask(
            Asking::LoseTheBank,
            said::UNSAVED_BANK_TITLE,
            question.to_owned(),
        );
        false
    }

    pub(super) fn bank_loss_answered(&mut self, reply: Reply) {
        let Some(command) = self.bank_loss.waiting.take() else {
            return;
        };
        if reply == Reply::No {
            self.report(command.kept());
            return;
        }
        self.bank_loss.allowed = true;
        match command {
            LosesTheBank::NewBank => self.replace_the_bank(BankCommand::New),
            LosesTheBank::LabKit => self.replace_the_bank(BankCommand::LabKit),
            LosesTheBank::OpenBank => self.open_a_bank(),
            LosesTheBank::Undo => self.undo(),
            LosesTheBank::Redo => self.redo(),
            LosesTheBank::DeleteTrack => self.remove_selected_track(),
            LosesTheBank::AssignSound(sound) => self.assign_the_sound_chosen(sound),
            LosesTheBank::CycleSound { backwards } => self.cycle_sound(backwards),
        }
        self.bank_loss.allowed = false;
    }
}
