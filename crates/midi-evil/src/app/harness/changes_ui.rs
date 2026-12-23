use super::{Panel, library::Library};
use crate::accessibility::Accessible;
use eframe::egui::{self, Key, Ui};
impl Panel {
    pub(super) fn changes_ui(
        &mut self,
        ui: &mut Ui,
        announcement: &mut Option<String>,
        changed: bool,
    ) -> bool {
        let Some(Library::Changes(changes)) = &self.chat.library else {
            return false;
        };
        let typing = changes.typing();
        let area = egui::ScrollArea::vertical()
            .max_height((ui.ctx().content_rect().height() - 320.).clamp(60., 380.))
            .show(ui, |ui| ui.monospace(&changes.display).rect);
        let visible =
            area.inner_rect.contains_rect(area.inner) && ui.clip_rect().contains_rect(area.inner);
        let subject_id = ui.make_persistent_id("git-subject");
        let mut subject_enter = false;
        if typing {
            let edit = ui.add(
                egui::TextEdit::singleline(&mut self.chat.git_selection.subject)
                    .id(subject_id)
                    .hint_text("Commit subject")
                    .char_limit(121),
            );
            let edit = edit.named("Commit subject");
            ui.label(format!(
                "{} of 120 bytes",
                self.chat.git_selection.subject.len()
            ));

            subject_enter = edit.has_focus() || edit.lost_focus();
        }
        if changes.busy() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(50));
        }
        if !visible && !changes.busy() {
            ui.label("Enlarge window to review.");
        }
        if changed {
            *announcement = Some(changes.display.clone());
        }
        let pressed = |ui: &Ui, key: Key| {
            ui.input(|input|input.events.iter().any(|event|matches!(event,egui::Event::Key{key:code,pressed:true,repeat:false,modifiers,..} if *code==key&&modifiers.is_none())))
        };
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            for label in changes.controls() {
                if label.starts_with("Up/Down") {
                    for (title, key, number) in
                        [("Previous", Key::ArrowUp, 8), ("Next", Key::ArrowDown, 9)]
                    {
                        let button = ui.add_enabled(visible && !changed, egui::Button::new(title));
                        if visible
                            && !changed
                            && ui.clip_rect().contains_rect(button.rect)
                            && (button.clicked() || pressed(ui, key))
                        {
                            action = Some(number);
                        }
                    }
                    continue;
                }
                let (key, number) = match label.split_whitespace().next() {
                    Some("F1") => (Key::F1, 1),
                    Some("F2") => (Key::F2, 2),
                    Some("F3") => (Key::F3, 3),
                    Some("F4") => (Key::F4, 4),
                    Some("F5") => (Key::F5, 5),
                    Some("F6") => (Key::F6, 6),
                    Some("Enter") => (Key::Enter, 10),
                    _ => continue,
                };
                let button = ui.add_enabled(visible && !changed, egui::Button::new(*label));
                if visible
                    && !changed
                    && ui.clip_rect().contains_rect(button.rect)
                    && (button.clicked()
                        || ((key != Key::Enter
                            || subject_enter
                            || ui.memory(|memory| memory.focused().is_none()))
                            && pressed(ui, key)))
                {
                    action = Some(number);
                }
            }
        });
        if !changes.writing()
            && (ui.button("Back to chat (Esc)").clicked() || pressed(ui, Key::Escape))
        {
            action = Some(0);
        }
        if let Some(number) = action {
            self.chat.change_action(number);
            if matches!(&self.chat.library, Some(Library::Changes(view)) if view.typing()) {
                ui.memory_mut(|memory| memory.request_focus(subject_id));
            }
            self.focus_message = self.chat.library.is_none();
            *announcement = self.chat.library.as_ref().map(Library::instructions);
            ui.ctx().request_repaint();
        }
        true
    }
}
