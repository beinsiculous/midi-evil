//! The Notes view: the roll and the note inspector under it, in the editor region, and the
//! Automation panel, a region of its own. They are drawn in that order, which is Tab's.

use super::*;
use crate::accessibility::Accessible;
use crate::piano_roll::{EditedSequence, edits::RollCommand};
use crate::regions::{self, Region};

impl StudioApp {
    pub(super) fn notes_view(&mut self, ui: &mut egui::Ui) {
        let context = piano_roll::sequence_context(&self.project, &self.roll, self.document);
        let Some(track) = self.project.tracks.get(context.track) else {
            return;
        };
        let mut to_arranger = false;
        ui.horizontal(|ui| {
            ui.heading(&track.name);
            if let Some(pattern) = context.pattern {
                ui.label(
                    RichText::new(format!(
                        "/ {} (shared P{:03})",
                        self.project.patterns[pattern].name,
                        pattern + 1
                    ))
                    .color(theme::PURPLE),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::platform::shows(ui.ctx(), crate::platform::Shown::Automation) {
                    ui.toggle_value(&mut self.show_automation, "Automation");
                }
                if ui.button("Arranger").clicked() {
                    to_arranger = true;
                }
            });
        });
        if to_arranger {
            self.select_view(View::Song);
            self.report(format!(
                "The arranger is shown; {} reaches it.",
                crate::key_help::next_region_chord(crate::platform::of(ui.ctx()))
            ));
            return;
        }
        let edited = EditedSequence::new(&self.project, context);
        let Some(sequence) = piano_roll::sequence_mut(&mut self.project, context) else {
            return;
        };
        if piano_roll::show(ui, &edited, sequence, &mut self.roll, &mut self.announcer) {
            self.dirty = true;
            self.status = if context.pattern.is_some() {
                "Shared pattern edited; all linked parts were updated".to_owned()
            } else {
                "Unique timeline notes edited".to_owned()
            };
        }
    }

    pub(super) fn note_inspector(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("note-inspector")
            .frame(theme::panel().inner_margin(egui::Margin::symmetric(12, 6)))
            .show(ui, |ui| {
                regions::group(ui, Region::Editor, |ui| self.note_inspector_fields(ui));
            });
    }

    /// The cursor's note, field by field. An edit here is the editor's own, so the selection
    /// stays on the notes it held even when a twin of one exists.
    fn note_inspector_fields(&mut self, ui: &mut egui::Ui) {
        let context = piano_roll::sequence_context(&self.project, &self.roll, self.document);
        let edited = EditedSequence::new(&self.project, context);
        let Some(sequence) = piano_roll::sequence_mut(&mut self.project, context) else {
            return;
        };
        piano_roll::reconcile(sequence, &mut self.roll, &edited, &mut self.announcer);
        let selection = self.roll.cursor.selection(context).clone();
        let cursor = selection.cursor();
        let Some((note_index, mut note)) =
            cursor.and_then(|index| sequence.notes().get(index).map(|note| (index, *note)))
        else {
            ui.horizontal(|ui| {
                theme::label(ui, "NOTE INSPECTOR");
                ui.label(
                    RichText::new("Select a note to edit pitch, velocity and timing")
                        .color(theme::MUTED),
                );
            });
            return;
        };
        let original = note;
        let mut remove = false;
        ui.horizontal_wrapped(|ui| {
            theme::label(ui, "NOTE");
            if selection.len() > 1 {
                ui.label(
                    RichText::new(format!("the cursor's note; {} selected", selection.len()))
                        .color(theme::MUTED),
                );
            }
            ui.label("Pitch");
            ui.add(egui::DragValue::new(&mut note.pitch).range(0..=127))
                .named("Pitch");
            ui.label("Velocity");
            ui.add(egui::DragValue::new(&mut note.velocity).range(1..=127))
                .named("Velocity");
            ui.label("Start");
            ui.add(
                egui::DragValue::new(&mut note.start_tick).range(
                    0..=edited
                        .grid
                        .pattern_length
                        .unwrap_or(u64::MAX)
                        .saturating_sub(1),
                ),
            )
            .named("Start in ticks");
            ui.label("Length");
            ui.add(egui::DragValue::new(&mut note.duration_ticks).range(1..=1_000_000))
                .named("Length in ticks");
            // The button removes what Delete removes, and says how much that is.
            let delete = match selection.len() {
                1 => "Delete note".to_owned(),
                count => format!("Delete {count} notes"),
            };
            remove = ui.button(delete).clicked();
        });
        if remove {
            piano_roll::run_command(
                sequence,
                &mut self.roll,
                &edited,
                RollCommand::Delete,
                &mut self.announcer,
            );
        } else if note != original {
            sequence.notes_mut()[note_index] = note;
            self.roll
                .cursor
                .set_selection(context, selection, sequence.notes());
        }
    }

    /// Whether the Automation panel is drawn this frame. The drawing asks it, and so does every
    /// route to the lane that runs before the drawing: last frame's lane may since have been
    /// hidden by another view chosen or another song opened.
    pub(super) fn automation_panel_shown(&self) -> bool {
        self.view() == View::Notes
            && self.show_automation
            && !self.project.tracks.is_empty()
            && crate::platform::shows(self.context(), crate::platform::Shown::Automation)
    }

    /// Whether the lane drawn last frame is still on screen in this one.
    pub(super) fn lane_shown(&self) -> bool {
        self.automation.editor.drawn && self.automation_panel_shown()
    }

    pub(super) fn automation_panel(&mut self, ui: &mut egui::Ui) {
        if !self.automation_panel_shown() {
            return;
        }
        egui::Panel::bottom("automation")
            .resizable(crate::platform::shows(
                ui.ctx(),
                crate::platform::Shown::ResizingPanels,
            ))
            .default_size(220.0)
            .min_size(150.0)
            .max_size(360.0)
            .show(ui, |ui| {
                regions::group(ui, Region::Automation, |ui| {
                    if let Some(status) = automation::show(
                        ui,
                        &mut self.project,
                        &mut self.automation,
                        &self.roll,
                        self.document,
                        &mut self.announcer,
                    ) {
                        self.dirty = true;
                        self.status = status;
                    }
                });
            });
        crate::accessibility::name_resize_handle(
            ui.ctx(),
            egui::Id::new("automation"),
            "Automation panel height, dragged with a pointer",
        );
    }
}
