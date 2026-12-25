use super::{PatchLab, PatchLabAction, egui, patch_lab, theme};
use crate::controls;
use crate::speech::{Unavailable, synth as speech};

/// Keeps patch navigation and audition/save actions outside the parameter scroll. Gives what was
/// asked for, and the button of the page shown.
pub(super) fn show(
    ui: &mut egui::Ui,
    lab: &mut PatchLab,
    track_name: &str,
) -> (Option<PatchLabAction>, egui::Id) {
    let compact = ui.available_height() < 360.0;
    let comparing = lab.is_comparing();
    let mut action = None;
    if !compact {
        ui.horizontal(|ui| {
            ui.heading("Evil Synth");
            ui.label(egui::RichText::new(&lab.patch.name).color(theme::PURPLE));
            theme::label(ui, format!("PATCH LAB  /  {track_name}"));
        });
    }
    ui.horizontal_wrapped(|ui| {
        if compact {
            let menu = ui.menu_button("Patch", |ui| {
                document_actions(ui, lab, &mut action);
                if action.is_some() {
                    ui.close();
                }
            });
            crate::accessibility::name_menu(ui.ctx(), &menu.response, speech::PATCH_MENU);
            if action.is_some() {
                // The item that was chosen goes with its menu.
                menu.response.request_focus();
            }
        } else {
            document_actions(ui, lab, &mut action);
        }
        let refused = lab
            .recording_active()
            .then_some(Unavailable::WhileTheMicrophoneRecords);
        let compare = egui::Button::new("Compare").selected(comparing);
        let (compare, pressed) = controls::command(ui, "compare", refused, compare, "Compare");
        compare.on_hover_text(
            "Audition the original preset; activate again to restore the parked edits",
        );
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
                .on_hover_text("Comparing the original preset; edited version is parked");
        } else if lab.has_unsaved_changes() {
            ui.label(egui::RichText::new("DRAFT").small().color(theme::IVORY))
                .on_hover_text("Unsaved sound draft; Save & assign updates song playback");
        }
        if compact {
            ui.add(egui::Label::new(&lab.patch.name).truncate())
                .on_hover_text(track_name);
        }
    });
    if !compact {
        ui.separator();
    }
    let page = patch_lab::tabs(ui, lab);
    (action, page)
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
