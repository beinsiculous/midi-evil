//! The view while the selected track's bank is not here to show: it is being read, or the visit
//! has not loaded it, or it could not be. No bank is shown and no pad plays, since the bank before
//! it is another track's; the way on is a file, or a bank begun here.

use eframe::egui;
use evil_beats::DrumKit;

use super::{BankCommand, BeatsPage, Outcome};
use crate::accessibility::Accessible;
use crate::regions::{self, Region};
use crate::speech::pads as speech;
use crate::theme;

pub(super) struct NoBank {
    /// Why, as the view says it for as long as it lasts.
    why: String,
    /// One of its two buttons had the focus when it was last drawn.
    pub had_focus: bool,
}

impl BeatsPage {
    /// Takes the bank in hand away and shows `why` there is none for the track.
    pub fn show_none(&mut self, why: String, track_index: usize) {
        let had_focus = self.no_bank.as_ref().is_some_and(|before| before.had_focus);
        self.load_instrument(DrumKit::empty("Untitled Kit"), None, track_index);
        self.focus_next = None;
        self.widget_id = None;
        self.no_bank = Some(NoBank { why, had_focus });
    }

    /// Why no bank is shown, while none is.
    pub fn why_none(&self) -> Option<&str> {
        self.no_bank.as_ref().map(|no_bank| no_bank.why.as_str())
    }

    pub(super) fn show_no_bank(&mut self, ui: &mut egui::Ui) -> Outcome {
        self.silence();
        let mut asked = None;
        let mut had_focus = false;
        if let Some(no_bank) = &self.no_bank {
            theme::label(ui, "BANK");
            ui.label(&no_bank.why);
        }
        ui.horizontal(|ui| {
            for (text, name, command) in [
                // The sound bar has a Load files of its own.
                (
                    "Load files…",
                    speech::LOAD_FILES_FOR_THIS_TRACK,
                    BankCommand::LoadFiles,
                ),
                ("New bank", "New bank", BankCommand::New),
            ] {
                let button = ui.button(text).named(name);
                if command == BankCommand::LoadFiles {
                    regions::prefer_stop(ui.ctx(), Region::Editor, button.id);
                }
                had_focus |= button.has_focus();
                if button.clicked() {
                    asked = Some(command);
                }
            }
        });
        if let Some(no_bank) = &mut self.no_bank {
            no_bank.had_focus = had_focus;
        }
        Outcome {
            hits: std::mem::take(&mut self.waiting_hits),
            said: None,
            asked,
        }
    }
}
