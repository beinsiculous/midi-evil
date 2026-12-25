//! Whose the keys are that an instrument hears from wherever the focus is: its own, or a field's
//! being typed in. A key that ends the typing takes the focus from the field in the frame it comes
//! in, with whatever was typed just before it, and egui drops the focus on an Escape before
//! anything of the application is asked. So what had the focus the frame before is remembered
//! here, and is given it back by an Escape that is the instrument's.

use eframe::egui;

/// What had the focus when the instrument was last drawn.
#[derive(Clone, Copy, Debug, Default)]
pub struct FocusBefore(Option<egui::Id>);

impl FocusBefore {
    /// Called once the instrument is drawn.
    pub fn remember(&mut self, ui: &egui::Ui) {
        self.0 = ui.memory(|memory| memory.focused());
    }

    /// Whether it was a field that is typed in.
    fn was_a_field(self, ui: &egui::Ui) -> bool {
        self.0.is_some_and(|focused| {
            egui::text_edit::TextEditState::load(ui.ctx(), focused).is_some()
        })
    }

    /// Whether this frame's keys are a field's: one that had the focus as they came, whether or
    /// not one of them ended the typing, or one that took it since. Asked once every field is
    /// drawn, since a value is made a field only as it is drawn with the focus.
    pub fn a_field_has_the_keys(self, ui: &egui::Ui) -> bool {
        self.was_a_field(ui) || ui.ctx().text_edit_focused()
    }

    /// Whether the Escape pressed this frame is the instrument's, and not a field's or a popup's.
    /// Where it is, the focus it took goes back where it was.
    pub fn escape_is_the_instruments(self, ui: &egui::Ui, behind_a_popup: bool) -> bool {
        if behind_a_popup || self.was_a_field(ui) {
            return false;
        }
        if let Some(focused) = self.0 {
            ui.memory_mut(|memory| {
                if memory.focused().is_none() {
                    memory.request_focus(focused);
                }
            });
        }
        true
    }
}
