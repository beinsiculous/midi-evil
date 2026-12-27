//! The Notes view: the roll and the note bar under it, in the editor region, and the
//! Automation panel, a region of its own. They are drawn in that order, which is Tab's.

use super::*;
use crate::piano_roll::{EditedSequence, note_bar};
use crate::regions::{self, Region};

impl StudioApp {
    pub(super) fn notes_view(&mut self, ui: &mut egui::Ui) {
        let context = piano_roll::sequence_context(&self.project, &self.roll, self.document);
        let Some(track) = self.project.tracks.get(context.track) else {
            return;
        };
        let (kind, name) = match context.pattern {
            Some(pattern) => (
                format!("SHARED P{:03}", pattern + 1),
                self.project.patterns[pattern].name.clone(),
            ),
            None => ("TIMELINE".to_owned(), track.name.clone()),
        };
        let header = piano_roll::Header {
            kind,
            name,
            automation: crate::platform::shows(ui.ctx(), crate::platform::Shown::Automation)
                .then_some(&mut self.show_automation),
        };
        let edited = EditedSequence::new(&self.project, context);
        let Some(sequence) = piano_roll::sequence_mut(&mut self.project, context) else {
            return;
        };
        let roll = &mut self.roll;
        if piano_roll::show(ui, &edited, sequence, roll, header, &mut self.announcer) {
            self.notes_edited(context.pattern.is_some());
        }
    }

    fn notes_edited(&mut self, shared: bool) {
        self.dirty = true;
        self.status = if shared {
            "Shared pattern edited; all linked parts were updated".to_owned()
        } else {
            "Unique timeline notes edited".to_owned()
        };
    }

    pub(super) fn note_bar(&mut self, ui: &mut egui::Ui) {
        let layout = crate::layout::of(ui.ctx());
        if layout.sideways {
            return;
        }
        let margin = if layout.is_phone() {
            egui::Margin::symmetric(8, 2)
        } else {
            egui::Margin::symmetric(12, 6)
        };
        egui::Panel::bottom("note-bar")
            .frame(theme::panel().inner_margin(margin))
            .show(ui, |ui| {
                if layout.is_phone() {
                    ui.spacing_mut().item_spacing.x = 4.0;
                }
                regions::group(ui, Region::Editor, |ui| {
                    let context =
                        piano_roll::sequence_context(&self.project, &self.roll, self.document);
                    let edited = EditedSequence::new(&self.project, context);
                    if let Some(sequence) = piano_roll::sequence_mut(&mut self.project, context) {
                        let roll = &mut self.roll;
                        if note_bar::show(ui, &edited, sequence, roll, &mut self.announcer) {
                            self.notes_edited(context.pattern.is_some());
                        }
                    }
                });
            });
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
        let layout = crate::layout::of(ui.ctx());
        let panel = if layout.is_phone() {
            // On a phone on its side the roll keeps its toolbar, whose Automation closes this.
            let toolbar = layout.target() + 2.0 * layout.view_margin().topf();
            let room = ui.available_height();
            let share = if layout.sideways {
                room - toolbar
            } else {
                room * 0.55
            };
            egui::Panel::bottom("automation").exact_size(share.max(0.0))
        } else {
            egui::Panel::bottom("automation")
                .default_size(220.0)
                .min_size(150.0)
                .max_size(360.0)
        };
        panel
            .resizable(
                !layout.is_phone()
                    && crate::platform::shows(ui.ctx(), crate::platform::Shown::ResizingPanels),
            )
            .show(ui, |ui| {
                regions::group(ui, Region::Automation, |ui| {
                    let phone = layout.is_phone();
                    let mut lane = |ui: &mut egui::Ui| {
                        automation::show(
                            ui,
                            &mut self.project,
                            &mut self.automation,
                            &self.roll,
                            self.document,
                            &mut self.announcer,
                        )
                    };
                    // A phone has less room than the lane and what edits its points.
                    let status = if phone {
                        let scroll = egui::ScrollArea::vertical()
                            .id_salt("automation-on-a-phone")
                            .auto_shrink(false)
                            .show(ui, |ui| crate::accessibility::following_the_focus(ui, lane));
                        crate::accessibility::name_scroll_bars(ui.ctx(), scroll.id, "Automation");
                        scroll.inner
                    } else {
                        lane(ui)
                    };
                    if let Some(status) = status {
                        self.dirty = true;
                        self.status = status;
                    }
                });
            });
        crate::accessibility::name_resize_handle(
            ui,
            "automation",
            "Automation panel height, dragged with a pointer",
        );
    }
}
