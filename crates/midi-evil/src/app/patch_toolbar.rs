use super::{PatchLab, PatchLabAction, egui, patch_lab, theme};

/// Keeps patch navigation and audition/save actions outside the parameter scroll.
pub(super) fn show(
    ui: &mut egui::Ui,
    lab: &mut PatchLab,
    track_name: &str,
    can_save: bool,
) -> Option<PatchLabAction> {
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
            ui.menu_button("Patch", |ui| {
                document_actions(ui, !comparing, true, &mut action);
            });
        } else {
            document_actions(ui, !comparing, false, &mut action);
        }
        if ui
            .add_enabled(
                !lab.recording_active(),
                egui::Button::new("Compare").selected(comparing),
            )
            .on_hover_text(
                "Audition the original preset; activate again to restore the parked edits",
            )
            .clicked()
        {
            action = Some(PatchLabAction::Compare);
        }
        if ui
            .add_enabled(!comparing && can_save, egui::Button::new("Save & assign…"))
            .clicked()
        {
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
    patch_lab::tabs(ui, lab);
    action
}

fn document_actions(
    ui: &mut egui::Ui,
    enabled: bool,
    close_menu: bool,
    action: &mut Option<PatchLabAction>,
) {
    for (caption, command) in [
        ("New", PatchLabAction::New),
        ("Load patch…", PatchLabAction::Open),
        ("Duplicate", PatchLabAction::Duplicate),
        ("Reset", PatchLabAction::Reset),
    ] {
        if ui
            .add_enabled(enabled, egui::Button::new(caption))
            .clicked()
        {
            *action = Some(command);
            if close_menu {
                ui.close();
            }
        }
    }
}
