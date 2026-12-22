use super::{Panel, library::Library, snapshot::Scope};
use crate::accessibility::Accessible;
use eframe::egui::{self, Key, Modifiers, Ui};
use std::path::Path;

impl Panel {
    pub(super) fn library_ui(
        &mut self,
        ui: &mut Ui,
        path: Option<&Path>,
        announcement: &mut Option<String>,
    ) -> bool {
        if self.chat.pending || self.chat.attachment.is_some() {
            return false;
        }
        let mut opened = false;
        if self.chat.library.is_none() {
            ui.horizontal_wrapped(|ui| {
                let shortcut = |ui: &mut Ui, label, key| {
                    let shortcut = egui::KeyboardShortcut::new(Modifiers::COMMAND, key);
                    ui.button(format!("{label} ({})", ui.ctx().format_shortcut(&shortcut)))
                        .clicked()
                        || ui.input_mut(|input| input.consume_shortcut(&shortcut))
                };
                if shortcut(ui, "Find", Key::F) {
                    self.chat.library = Some(Library::Find(String::new()));
                } else if shortcut(ui, "Local history", Key::J) {
                    self.chat.library = Some(Library::snapshots(Scope {
                        app: "midi-evil",
                        project: path.map(Path::to_owned),
                    }));
                }
            });
            if self.chat.library.is_none() {
                return false;
            }
            self.chat.select_reply(None);
            self.copy_notice = None;
            opened = true;
        }
        let updated = self.chat.poll_library();
        let mut action = None;
        let mut back = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape));
        let claude = self.chat.claude;
        ui.strong(if claude { "Claude" } else { "Codex" });
        let Some(view) = &mut self.chat.library else {
            return false;
        };
        if view.busy() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(40))
        }
        let keys = [Key::F1, Key::F2, Key::F3, Key::F4];
        if let Library::Find(query) = view {
            let edit = ui
                .add(
                    egui::TextEdit::singleline(query)
                        .hint_text("Find in questions and answers")
                        .id_salt(("find-chat", claude))
                        .char_limit(64)
                        .desired_width(f32::INFINITY),
                )
                .named("Find in questions and answers");
            if opened || (edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter))) {
                edit.request_focus()
            }
            let matches = self.chat.matches();
            if edit.changed() || opened {
                *announcement = Some(format!("{} matching replies", matches.len()))
            }
            if matches.is_empty() {
                ui.label("No matches.");
            }
            egui::ScrollArea::vertical()
                .max_height(300.0)
                .show(ui, |ui| {
                    for (index, (_, excerpt)) in matches.iter().enumerate() {
                        if ui.button(format!("F{}  {excerpt}", index + 1)).clicked()
                            || ui.input_mut(|input| input.consume_key(Modifiers::NONE, keys[index]))
                        {
                            action = Some(index + 1);
                        }
                    }
                });
        } else {
            let instructions = view.instructions();
            ui.label(&instructions);
            if updated || opened {
                *announcement = Some(instructions)
            }
            ui.horizontal_wrapped(|ui| {
                for (index, label) in view.controls().iter().copied().enumerate() {
                    let (key, number) = if view.confirming() {
                        (Key::F6, 6)
                    } else {
                        (keys[index], index + 1)
                    };
                    if ui.button(label).clicked()
                        || ui.input_mut(|input| input.consume_key(Modifiers::NONE, key))
                    {
                        action = Some(number)
                    }
                }
            });
        }
        back |= ui.button("Back to chat (Esc)").clicked();
        if back {
            self.chat.library = None
        } else if let Some(number) = action {
            self.chat.library_action(number);
            *announcement = self
                .chat
                .library
                .as_ref()
                .map(Library::instructions)
                .or_else(|| self.chat.position());
        }
        if self.chat.library.is_none() {
            self.focus_message = back;
        }
        if opened || back || action.is_some() {
            ui.ctx().request_repaint()
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::test_harness::*;
    use eframe::egui::{Key, Modifiers};
    #[test]
    fn find_keeps_enter_out_of_the_draft_and_escape_returns_to_chat() {
        let mut harness = Harness::new(project_with(&[&[]]));
        harness.key(plain(Key::F8));
        let chat = &mut harness.app.chat.chat;
        chat.record("q".into(), "```\n  example\n```");
        chat.draft = "keep".into();
        harness.key(press(Key::F, Modifiers::COMMAND));
        harness.key(plain(Key::Enter));
        assert!(!harness.app.chat.chat.pending);
        harness.key(plain(Key::F1));
        assert_eq!(harness.app.chat.chat.reading, Some(0));
        harness.run(vec![]);
        harness.key(plain(Key::Enter));
        assert!(!harness.app.chat.chat.pending);
        harness.key(plain(Key::F1));
        assert_eq!(harness.app.chat.chat.snippet(), Some(("", "  example\n")));
        harness.key(press(Key::J, Modifiers::COMMAND));
        harness.key(plain(Key::Escape));
        assert!(harness.app.chat.open);
        assert_eq!(harness.app.chat.chat.draft, "keep");
        assert!(harness.app.chat.chat.library.is_none());
    }
}
