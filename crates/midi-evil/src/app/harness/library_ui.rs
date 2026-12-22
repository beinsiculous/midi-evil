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
                } else if self.chat.code.is_none() && shortcut(ui, "Files", Key::L) {
                    self.chat.sources(std::env::current_dir().ok(), None, 0);
                } else if shortcut(ui, "Tests", Key::T) {
                    self.chat.library = Some(Library::Tests(super::test_runner::Tests::preview(
                        std::env::current_dir().ok(),
                    )));
                } else if shortcut(ui, "Undo edit", Key::U) {
                    self.chat.review_undo();
                    if self.chat.library.is_none() {
                        *announcement = self.chat.error.map(str::to_owned);
                    }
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
            if !matches!(self.chat.library, Some(Library::Source(_))) {
                self.chat.select_reply(None);
            }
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
        if let Library::Source(viewer) = view {
            let mut action = None;
            let mut changed = updated || opened;
            ui.horizontal_wrapped(|ui| {
                for (label, key) in [
                    ("Previous file", Key::ArrowLeft),
                    ("Next file", Key::ArrowRight),
                    ("Open (Enter)", Key::Enter),
                    ("Earlier lines", Key::ArrowUp),
                    ("Later lines", Key::ArrowDown),
                ] {
                    let response = ui.add_enabled(!viewer.busy(), egui::Button::new(label));
                    if response.clicked() {
                        action = Some(key)
                    }
                }
            });
            let mut stage = None;
            ui.horizontal_wrapped(|ui| {
                for (label, down, extend) in [
                    ("Line up", false, false),
                    ("Line down", true, false),
                    ("Extend up", false, true),
                    ("Extend down", true, true),
                ] {
                    let modifiers = if extend {
                        Modifiers::SHIFT
                    } else {
                        Modifiers::CTRL
                    };
                    let key = if down { Key::ArrowDown } else { Key::ArrowUp };
                    if ui.button(label).clicked()
                        || ui.input_mut(|input| input.consume_key(modifiers, key))
                    {
                        changed |= viewer.step(down, extend);
                    }
                }
                for (label, key) in [("Attach (F2)", Key::F2), ("Suggest edit (F3)", Key::F3)] {
                    if ui.button(label).clicked()
                        || ui.input_mut(|input| input.consume_key(Modifiers::NONE, key))
                    {
                        stage = Some(key == Key::F3);
                    }
                }
            });
            let shortcut = if !viewer.busy() && action.is_none() && !back {
                let allow_enter = ui.memory(|memory| memory.focused().is_none());
                ui.input_mut(|input| {
                    [
                        Key::ArrowLeft,
                        Key::ArrowRight,
                        Key::ArrowUp,
                        Key::ArrowDown,
                        Key::Enter,
                    ]
                    .into_iter()
                    .find(|key| {
                        (*key != Key::Enter || allow_enter)
                            && input.consume_key(Modifiers::NONE, *key)
                    })
                })
            } else {
                None
            };
            changed |= match action.or(shortcut) {
                Some(Key::ArrowLeft) => viewer.select(-1),
                Some(Key::ArrowRight) => viewer.select(1),
                Some(key @ (Key::ArrowUp | Key::ArrowDown)) => viewer.page(key == Key::ArrowDown),
                Some(Key::Enter) => viewer.open(),
                _ => false,
            };
            let title = viewer.title();
            let body = viewer.body();
            ui.strong(&title);
            let mut area = egui::ScrollArea::vertical()
                .id_salt("source-preview")
                .max_height((ui.ctx().content_rect().height() - 300.0).clamp(64.0, 360.0));
            if changed {
                area = area.vertical_scroll_offset(0.0);
                *announcement = Some(format!(
                    "{title}. {}",
                    body.lines().next().unwrap_or_default()
                ));
                ui.ctx().request_repaint();
            }
            area.show(ui, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(body).monospace()).wrap());
                let page = ui.clip_rect().height() * 0.8;
                for (key, delta) in [(Key::PageUp, page), (Key::PageDown, -page)] {
                    if ui.input_mut(|input| input.consume_key(Modifiers::NONE, key)) {
                        ui.scroll_with_delta(egui::vec2(0.0, delta));
                    }
                }
            });
            if back || ui.button("Back to reply (Esc)").clicked() {
                self.chat.close_source();
                self.focus_message = self.chat.reading.is_none();
                ui.ctx().request_repaint();
                *announcement = Some(self.chat.position().unwrap_or_else(|| "All replies".into()));
            } else if let Some(propose) = stage {
                if self.chat.stage_source(propose) {
                    self.focus_message = true;
                    *announcement = Some("Source staged. Review before sending.".into());
                } else {
                    if let Some(Library::Source(viewer)) = &self.chat.library {
                        *announcement = Some(
                            viewer
                                .notice
                                .unwrap_or("Open a nonempty source file first.")
                                .into(),
                        );
                    }
                }
                ui.ctx().request_repaint()
            }
            return true;
        }
        if let Library::Tests(tests) = view {
            let instructions = tests.instructions();
            let height = (ui.ctx().content_rect().height() - 260.0).max(80.0);
            let output = egui::ScrollArea::vertical()
                .id_salt("test-output")
                .max_height(height)
                .show(ui, |ui| {
                    let label = ui.add(
                        egui::Label::new(egui::RichText::new(&instructions).monospace()).wrap(),
                    );
                    for (key, offset) in
                        [(Key::PageUp, height * 0.8), (Key::PageDown, -height * 0.8)]
                    {
                        if ui.input_mut(|input| input.consume_key(Modifiers::NONE, key)) {
                            ui.scroll_with_delta(egui::vec2(0.0, offset));
                        }
                    }
                    label.rect
                });
            if opened || updated {
                *announcement = Some(if opened {
                    instructions
                } else {
                    instructions.lines().next().unwrap_or_default().to_owned()
                });
            }
            if tests.busy() {
                if ui.button("Cancel tests (F1)").clicked()
                    || ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F1))
                {
                    action = Some(1);
                }
            } else if tests.confirming() {
                let visible = output.inner_rect.contains_rect(output.inner)
                    && ui.clip_rect().contains_rect(output.inner);
                if !visible {
                    ui.label("Enlarge window to run tests.");
                }
                let clicked = ui
                    .add_enabled(visible, egui::Button::new("Run tests (F6)"))
                    .clicked();
                let pressed=ui.input(|input|input.events.iter().any(|event|{
 matches!(event,egui::Event::Key{key:Key::F6,pressed:true,repeat:false,modifiers,..} if modifiers.is_none())
 }));
                if visible && !opened && (clicked || pressed) {
                    action = Some(6);
                }
            }
        } else if let Library::Review(review) = view {
            let instructions = review.instructions();
            let label =
                ui.add(egui::Label::new(egui::RichText::new(&instructions).monospace()).wrap());
            if updated {
                *announcement = Some(format!("{instructions} {}", review.controls().join(" ")));
            }
            if !review.controls().is_empty() {
                let (key, number, title) = if !review.confirming_write() {
                    (Key::F3, 3, "Next (F3)")
                } else {
                    (Key::F6, 6, "Apply replacement (F6)")
                };
                let visible = ui.clip_rect().contains_rect(label.rect);
                if !visible {
                    ui.label("Enlarge window to continue.");
                }
                let response = ui
                    .push_id(number, |ui| {
                        ui.add_enabled(visible, egui::Button::new(title))
                    })
                    .inner;
                let pressed=ui.input(|input| input.events.iter().any(|event| {
 matches!(event,egui::Event::Key{key:pressed_key,pressed:true,repeat:false,modifiers,..} if *pressed_key==key&&modifiers.is_none())
 }));
                if visible && !updated && (response.clicked() || pressed) {
                    action = Some(number)
                }
            }
        } else if let Library::Find(query) = view {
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
        if self.chat.saving_source() {
            return true;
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
                .map(|view| {
                    if matches!(view, Library::Review(_)) {
                        format!("{} {}", view.instructions(), view.controls().join(" "))
                    } else {
                        view.instructions()
                    }
                })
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
