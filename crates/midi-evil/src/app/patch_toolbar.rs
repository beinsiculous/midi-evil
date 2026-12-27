use super::{PatchLab, PatchLabAction, egui, patch_lab, theme};
use crate::accessibility::Accessible;
use crate::controls;
use crate::speech::{Unavailable, synth as speech};

/// Keeps the patch's commands and the pages outside the parameter scroll, in one row where it has
/// the width. Gives what was asked for, and the button of the page shown.
pub(super) fn show(ui: &mut egui::Ui, lab: &mut PatchLab) -> (Option<PatchLabAction>, egui::Id) {
    let comparing = lab.is_comparing();
    let mut action = None;
    let page = ui.horizontal_wrapped(|ui| {
        let button = egui::Button::new("Patch");
        let menu = controls::menu_of_commands(ui, button, speech::PATCH_MENU, |ui| {
            document_actions(ui, lab, &mut action);
            if action.is_some() {
                ui.close();
            }
        });
        if action.is_some() {
            // The item that was chosen goes with its menu.
            menu.request_focus();
        }
        let refused = lab
            .recording_active()
            .then_some(Unavailable::WhileTheMicrophoneRecords);
        let compare = egui::Button::new("Compare").selected(comparing);
        let (compare, pressed) = controls::command(ui, "compare", refused, compare, "Compare");
        compare
            .explained("Audition the original preset; activate again to restore the parked edits");
        if pressed {
            action = Some(PatchLabAction::Compare);
        }
        // Of the edits, whichever patch is shown.
        let save = "Save & assign…";
        if controls::command(ui, "save", None, egui::Button::new(save), save).1 {
            action = Some(PatchLabAction::SaveAs);
        }
        if comparing {
            ui.label(egui::RichText::new("ORIGINAL").small().color(theme::IVORY))
                .explained("Comparing the original preset; edited version is parked");
        } else if lab.has_unsaved_changes() {
            ui.label(egui::RichText::new("DRAFT").small().color(theme::IVORY))
                .explained("Unsaved sound draft; Save & assign updates song playback");
        }
        if crate::layout::of(ui.ctx()).is_phone() {
            return patch_lab::page_list(ui, lab);
        }
        ui.separator();
        patch_lab::tabs(ui, lab)
    });
    (action, page.inner)
}

fn document_actions(ui: &mut egui::Ui, lab: &PatchLab, action: &mut Option<PatchLabAction>) {
    let comparing = lab.is_comparing().then_some(Unavailable::ComparingPatches);
    let nothing_reset = (!lab.can_undo_reset()).then_some(Unavailable::NoResetToUndo);
    for (caption, command, refused) in [
        ("New", PatchLabAction::New, None),
        ("Load patch…", PatchLabAction::Open, None),
        ("Duplicate", PatchLabAction::Duplicate, None),
        ("Reset", PatchLabAction::Reset, None),
        (speech::UNDO_RESET, PatchLabAction::UndoReset, nothing_reset),
    ] {
        let refused = comparing.or(refused);
        if controls::command(ui, caption, refused, egui::Button::new(caption), caption).1 {
            *action = Some(command);
        }
    }
}
