use super::{Panel, library::Library, snapshot::Scope};
use crate::accessibility::Accessible;
use eframe::egui::{self, Key, Modifiers, Ui};
use std::path::Path;

fn diagnostic_announcement(text: &str) -> String {
    let mut lines = text.lines();
    let mut announcement = lines.by_ref().take(3).collect::<Vec<_>>();
    if let Some(cursor) = lines.find(|line| line.starts_with("> ")) {
        announcement.push(cursor);
    }
    announcement.join("\n")
}

impl Panel {
    pub(super) fn library_ui(
        &mut self,
        ui: &mut Ui,
        path: Option<&Path>,
        announcement: &mut Option<String>,
    ) -> bool {
        if self.chat.pending {
            return false;
        }
        if self.formatter.is_some() {
            self.format_ui(ui, announcement);
            return true;
        }
        let mut opened = std::mem::take(&mut self.navigator.opened_library);
        if self.chat.library.is_none() {
            ui.horizontal_wrapped(|ui| {
                let shortcut = |ui: &mut Ui, label, key| {
                    let shortcut = egui::KeyboardShortcut::new(Modifiers::COMMAND, key);
                    matches!(key, Key::P | Key::T | Key::I)
                        && ui
                            .button(format!("{label} ({})", ui.ctx().format_shortcut(&shortcut)))
                            .clicked()
                        || ui.input_mut(|input| input.consume_shortcut(&shortcut))
                };
                let staged = self.chat.attachment.is_some();
                if shortcut(ui, "Context", Key::I) {
                    self.chat.manifest(self.chat.draft.len());
                } else if !staged && shortcut(ui, "Git", Key::G) {
                    self.chat.changes(Some(".".into()));
                } else if !staged && shortcut(ui, "Find", Key::F) {
                    self.chat.library = Some(Library::Find(String::new()));
                } else if self.chat.code.is_none() && shortcut(ui, "Files", Key::L) {
                    self.chat.sources(std::env::current_dir().ok(), None, 0);
                } else if shortcut(ui, "Project", Key::P) {
                    self.chat.browse_project(Some(".".into()));
                } else if !self.chat.editing() && shortcut(ui, "Tests", Key::T) {
                    // Resolve the live working directory again before approval, even after a rename.
                    self.chat.preview_tests(&mut self.other, Some(".".into()));
                } else if !staged && shortcut(ui, "Undo edit", Key::U) {
                    self.chat.review_undo();
                    if self.chat.library.is_none() {
                        *announcement = self.chat.error.map(str::to_owned);
                    }
                } else if !staged && shortcut(ui, "Local history", Key::J) {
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
        let mut updated = self.chat.poll_library();
        if updated && !self.chat.validate_tests(&mut self.other) {
            ui.ctx().request_repaint();
            *announcement = self.chat.error.map(str::to_owned);
            self.focus_message = true;
            return true;
        }
        if self.choose_command(ui, announcement) {
            return true;
        }
        if self.changes_ui(ui, announcement, opened || updated) {
            return true;
        }
        let mut open_location = false;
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
        if let Library::Project(browser) = view {
            let close = super::project_ui::show(
                ui,
                browser,
                opened,
                updated,
                &mut self.focus_message,
                announcement,
            );
            if back || close {
                self.chat.library = None;
                self.focus_message = true;
                ui.ctx().request_repaint();
            }
            return true;
        }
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
                    if viewer.explorer.is_some() && !matches!(key, Key::ArrowUp | Key::ArrowDown) {
                        continue;
                    }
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
                super::project_ui::source_rows(ui, viewer, &body, announcement);
                let page = ui.clip_rect().height() * 0.8;
                for (key, delta) in [(Key::PageUp, page), (Key::PageDown, -page)] {
                    if ui.input_mut(|input| input.consume_key(Modifiers::NONE, key)) {
                        ui.scroll_with_delta(egui::vec2(0.0, delta));
                    }
                }
            });
            if !back
                && !changed
                && !viewer.busy()
                && stage.is_none()
                && self.chat.attachment.is_none()
                && let Some((source, target)) = viewer.opened()
                && super::formatting::eligible(source, target)
                && (ui.button("Format file… (F5)").clicked()
                    || ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F5)))
            {
                let preview = super::formatting::Format::new(source.clone(), target.clone());
                *announcement = Some(preview.prompt());
                self.formatter = Some(preview);
                ui.ctx().request_repaint();
                return true;
            }
            let from_project = viewer.explorer.is_some();
            let from_tests = viewer.tests.is_some();
            if back
                || (viewer.changes.is_some()
                    && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F1)))
                || ui
                    .button(if viewer.changes.is_some() {
                        "Back to Git (F1 or Esc)"
                    } else if viewer.explorer.is_some() {
                        "Back to project (Esc)"
                    } else if from_tests {
                        "Back to tests (Esc)"
                    } else {
                        "Back to reply (Esc)"
                    })
                    .clicked()
            {
                self.chat.close_source();
                if !self.chat.validate_tests(&mut self.other) {
                    *announcement = self.chat.error.map(str::to_owned);
                    self.focus_message = true;
                    ui.ctx().request_repaint();
                    return true;
                }
                self.follow_diagnostic = from_tests;
                self.focus_message = self.chat.reading.is_none();
                ui.ctx().request_repaint();
                *announcement = Some(
                    if let Some(Library::Changes(changes)) = &self.chat.library {
                        changes.display.clone()
                    } else if from_project {
                        "Project files".into()
                    } else if from_tests {
                        "Test results".into()
                    } else {
                        self.chat.position().unwrap_or_else(|| "All replies".into())
                    },
                );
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
            if tests.previous() {
                ui.strong("Previous results · source may have changed");
            }
            if let Some(result) = tests.result.as_mut().filter(|result| result.available()) {
                ui.horizontal_wrapped(|ui| {
                    // egui also matches Shift+Arrow against an unmodified arrow.
                    for (label, down, extend) in [
                        ("Extend up", false, true),
                        ("Extend down", true, true),
                        ("Line up", false, false),
                        ("Line down", true, false),
                    ] {
                        let key = if down { Key::ArrowDown } else { Key::ArrowUp };
                        let modifiers = if extend {
                            Modifiers::SHIFT
                        } else {
                            Modifiers::NONE
                        };
                        if ui.button(label).clicked()
                            || ui.input_mut(|input| input.consume_key(modifiers, key))
                        {
                            result.step(down, extend);
                            updated = true;
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for (label, key, number) in [
                        ("Attach (F2)", Key::F2, 2),
                        ("Next location (F4)", Key::F4, 4),
                    ] {
                        if ui.button(label).clicked()
                            || ui.input_mut(|input| input.consume_key(Modifiers::NONE, key))
                        {
                            action = Some(number);
                        }
                    }
                    open_location = ui.button("Open (Enter)").clicked()
                        || (ui.memory(|memory| memory.focused().is_none())
                            && ui
                                .input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter)));
                });
            }
            if updated {
                tests.remember_selection(
                    tests.saved_slot(&mut self.chat.retained, &mut self.chat.verification),
                );
            }
            let follow = std::mem::take(&mut self.follow_diagnostic) || updated;
            let (instructions, focus) = if let Some(result) = &tests.result {
                let output = result.output();
                (output.text, output.focus)
            } else {
                (tests.instructions(), 0)
            };
            let height = (ui.ctx().content_rect().height() - 260.0).max(80.0);
            let mut area = egui::ScrollArea::vertical()
                .id_salt("test-output")
                .max_height(height);
            if opened || (follow && focus == 0) {
                area = area.vertical_scroll_offset(0.0);
            }
            let output = area.show(ui, |ui| {
                let (before, current_and_later) = instructions.split_at(focus);
                if !before.is_empty() {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(before.trim_end_matches('\n')).monospace(),
                        )
                        .wrap(),
                    );
                }
                let label = ui.add(
                    egui::Label::new(egui::RichText::new(current_and_later).monospace()).wrap(),
                );
                if follow && focus > 0 {
                    let mut row = label.rect;
                    row.max.y = row.min.y + ui.text_style_height(&egui::TextStyle::Monospace);
                    ui.scroll_to_rect(row, Some(egui::Align::Center));
                }
                for (key, offset) in [(Key::PageUp, height * 0.8), (Key::PageDown, -height * 0.8)] {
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
                    diagnostic_announcement(&instructions)
                });
            }
            let visible = output.inner_rect.contains_rect(output.inner)
                && ui.clip_rect().contains_rect(output.inner);
            action = super::command_ui::command_controls(ui, tests, visible, opened, action);
        } else if let Library::Review(review) = view {
            let instructions = review.instructions();
            let label =
                ui.add(egui::Label::new(egui::RichText::new(&instructions).monospace()).wrap());
            if updated {
                *announcement = Some(format!("{instructions} {}", review.controls().join(" ")));
            }
            let visible = ui.clip_rect().contains_rect(label.rect);
            if !visible {
                ui.label("Enlarge window to continue.");
            }
            ui.horizontal_wrapped(|ui|{
                for title in review.controls(){
                    let (key,number)=match title.as_bytes()[1]{
                        b'1'=>(Key::F1,1),b'2'=>(Key::F2,2),b'3'=>(Key::F3,3),b'4'=>(Key::F4,4),b'6'=>(Key::F6,6),_=>continue,
                    };
                    let button=ui.push_id(title,|ui|ui.add_enabled(visible,egui::Button::new(*title))).inner;
                    let pressed=ui.input(|input| input.events.iter().any(|event| matches!(event,egui::Event::Key{key:pressed_key,pressed:true,repeat:false,modifiers,..} if *pressed_key==key&&modifiers.is_none())));
                    if visible && !updated && ui.clip_rect().contains_rect(button.rect) && (button.clicked() || pressed){action=Some(number);}
                }
            });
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
            if matches!(view, Library::Manifest(_)) {
                egui::ScrollArea::vertical()
                    .max_height((ui.ctx().content_rect().height() - 230.).max(60.))
                    .show(ui, |ui| {
                        ui.label(&instructions);
                    });
            } else {
                ui.label(&instructions);
            }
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
        if let Some(Library::Review(review)) = &mut self.chat.library
            && review.return_source.is_some()
        {
            if back || ui.button("Back to source (Esc)").clicked() {
                self.chat.library = review
                    .return_source
                    .take()
                    .map(|viewer| Library::Source(*viewer));
                *announcement = Some("Back to source. File unchanged.".into());
                ui.ctx().request_repaint();
                return true;
            }
        } else {
            back |= ui.button("Back to chat (Esc)").clicked();
        }
        if (open_location || matches!(action, Some(2 | 3 | 4 | 6)))
            && !self.chat.validate_tests(&mut self.other)
        {
            *announcement = self.chat.error.map(str::to_owned);
            self.focus_message = true;
            ui.ctx().request_repaint();
            return true;
        }
        if back {
            self.chat.library = None
        } else if open_location {
            self.chat.open_diagnostic();
            self.follow_diagnostic = matches!(self.chat.library, Some(Library::Tests(_)));
            *announcement = self
                .chat
                .library
                .as_ref()
                .map(|view| diagnostic_announcement(&view.instructions()));
            ui.ctx().request_repaint();
        } else if let Some(number) = action {
            self.chat.library_action(number);
            self.follow_diagnostic = matches!(self.chat.library, Some(Library::Tests(_)));
            *announcement = self
                .chat
                .library
                .as_ref()
                .map(|view| {
                    if matches!(view, Library::Tests(_)) {
                        diagnostic_announcement(&view.instructions())
                    } else if matches!(view, Library::Review(_)) {
                        format!("{} {}", view.instructions(), view.controls().join(" "))
                    } else {
                        view.instructions()
                    }
                })
                .or_else(|| self.chat.position());
        }
        if self.chat.library.is_none() {
            self.focus_message = back || self.chat.has_selection();
            if let Some(item) = &self.chat.attachment {
                *announcement = Some(format!("{} staged. Review before sending.", item.label()));
            }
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
    fn shift_extends_diagnostics_and_enter_keeps_the_draft_private() {
        use super::super::{diagnostics::Diagnostics, library::Library, test_runner::Tests};
        let mut harness = Harness::new(project_with(&[&[]]));
        harness.key(plain(Key::F8));
        let mut tests = Tests::preview(std::env::current_dir().ok());
        tests.result = Some(Diagnostics::new(
            "Failed\nprivate\nerror\n --> main.rs:3:2".into(),
        ));
        harness.app.chat.chat.library = Some(Library::Tests(tests));
        harness.app.chat.chat.draft = "why".into();
        harness.key(plain(Key::F4));
        harness.key(press(Key::ArrowUp, Modifiers::SHIFT));
        harness.key(plain(Key::F2));
        harness.run(vec![]);
        harness.key(plain(Key::Enter));
        let chat = &harness.app.chat.chat;
        assert_eq!(
            chat.attachment.as_ref().unwrap().summary,
            "error\n --> main.rs:3:2"
        );
        assert!(!chat.pending);
        assert_eq!(chat.draft, "why");
    }

    #[test]
    fn invalidated_test_approval_returns_to_a_named_send_action() {
        use super::super::{library::Library, test_runner::Tests};
        let mut harness = Harness::new(project_with(&[&[]]));
        harness.key(plain(Key::F8));
        let root = tempfile::tempdir().unwrap();
        let manifest = root.path().join("Cargo.toml");
        std::fs::write(&manifest, "[workspace]").unwrap();
        let chat = &mut harness.app.chat.chat;
        chat.draft = "keep".into();
        chat.library = Some(Library::Tests(Tests::preview(Some(root.path().into()))));
        harness.run(vec![]);
        std::fs::remove_file(manifest).unwrap();
        harness.key(plain(Key::F6));
        harness.run(vec![]);
        harness.node("Send");
        let chat = &harness.app.chat.chat;
        assert!(chat.library.is_none() && !chat.pending);
        assert_eq!(chat.draft, "keep");
        assert_eq!(chat.error, Some("Project changed. Reopen tests."));
    }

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
