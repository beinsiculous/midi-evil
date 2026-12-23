//! Read completed answers without changing the message or staging a song summary.
use super::{
    Panel,
    markdown::{self, Line},
    replies::{Block, blocks},
};
use eframe::egui::{self, Key, Modifiers, Ui};

fn render_answer(ui: &mut Ui, parts: Vec<Block<'_>>) {
    for block in parts {
        match block {
            Block::Prose(text) => {
                for line in text.lines() {
                    let label = match markdown::style(line) {
                        Line::Heading(title) => egui::RichText::new(title).heading().strong(),
                        Line::Bullet(item) => egui::RichText::new(format!("•  {item}")),
                        Line::Quote(body) => egui::RichText::new(format!(">  {body}")).italics(),
                        Line::Plain(body) => egui::RichText::new(body),
                    };
                    ui.add(egui::Label::new(label).wrap());
                }
            }
            Block::Code { language, text } => {
                egui::Frame::group(ui.style())
                    .fill(ui.visuals().code_bg_color)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let title = if language.is_empty() {
                            "Code".to_owned()
                        } else {
                            format!("Code  /  {language}")
                        };
                        ui.strong(title);
                        let code = text
                            .strip_suffix('\n')
                            .unwrap_or(text)
                            .replace('\t', "    ");
                        ui.add(egui::Label::new(egui::RichText::new(code).monospace()).wrap());
                    });
            }
        }
    }
}

impl Panel {
    fn browse_controls(&mut self, ui: &mut Ui) -> bool {
        let mut moved = ui.input_mut(|input| {
            if self.chat.reading.is_some() && input.consume_key(Modifiers::NONE, Key::F1) {
                self.chat.cycle_code()
            } else if input.consume_key(Modifiers::COMMAND, Key::PageUp) {
                self.chat.browse(true)
            } else if input.consume_key(Modifiers::COMMAND, Key::PageDown) {
                self.chat.browse(false)
            } else {
                false
            }
        });
        let mut direction = None;
        let mut all = false;
        ui.horizontal_wrapped(|ui| {
            if let Some(position) = self.chat.position() {
                ui.strong(position);
                if ui
                    .add_enabled(
                        self.chat.reading != Some(0),
                        egui::Button::new("Older reply"),
                    )
                    .clicked()
                {
                    direction = Some(true);
                }
                if ui
                    .add_enabled(
                        self.chat.reading != self.chat.questions.len().checked_sub(1),
                        egui::Button::new("Newer reply"),
                    )
                    .clicked()
                {
                    direction = Some(false);
                }
                if ui.button("Cycle code (F1)").clicked() {
                    moved |= self.chat.cycle_code();
                }
                all = ui.button("All replies").clicked();
            } else if ui.button("Read replies").clicked() {
                direction = Some(true);
            }
            let shortcut = ui.ctx().format_shortcut(&egui::KeyboardShortcut::new(
                Modifiers::COMMAND,
                Key::PageUp,
            ));
            let next = ui.ctx().format_shortcut(&egui::KeyboardShortcut::new(
                Modifiers::COMMAND,
                Key::PageDown,
            ));
            if self.chat.reading.is_none() {
                ui.label(format!("{shortcut} / {next}"));
            }
        });
        if all {
            self.chat.select_reply(None);
            return true;
        }
        moved || direction.is_some_and(|older| self.chat.browse(older))
    }

    pub(super) fn transcript(&mut self, ui: &mut Ui, height: f32) -> Option<String> {
        let chat = &self.chat;
        let available = !chat.pending && chat.attachment.is_none() && !chat.transcript.is_empty();
        let changed = available && self.browse_controls(ui);
        if changed {
            self.copy_notice = None;
        }
        let chat = &self.chat;
        let preview = chat.attachment.as_ref().filter(|_| !chat.pending);
        let mut source = None;
        let mut copy = None;
        let mut copy_code = None;
        let mut area = egui::ScrollArea::vertical()
            .id_salt((
                "harness-transcript",
                chat.claude,
                preview.is_some(),
                chat.reading,
                chat.code,
            ))
            .stick_to_bottom(chat.reading.is_none() && preview.is_none())
            .max_height((height - if available { 337.0 } else { 250.0 }).clamp(64.0, 350.0));
        if changed {
            if chat.reading.is_some() {
                area = area.vertical_scroll_offset(0.0);
            }
            ui.ctx().request_repaint();
        }
        area.show(ui, |ui| {
            if let Some(attachment) = preview {
                if attachment.selection.is_some() {
                    ui.strong(if chat.excerpt().is_none() {
                        "Review diagnostics for secrets before sending"
                    } else if chat.excerpt().is_some_and(|source| source.propose) {
                        "Review source before requesting a replacement"
                    } else {
                        "Review source before sending"
                    });
                    ui.add(
                        egui::Label::new(egui::RichText::new(&attachment.summary).monospace())
                            .wrap(),
                    );
                } else {
                    ui.strong("Review this snapshot, then choose Send with summary");
                    ui.label(&attachment.summary);
                }
                let page = ui.clip_rect().height() * 0.8;
                for (key, delta) in [(Key::PageUp, page), (Key::PageDown, -page)] {
                    if ui.input_mut(|input| input.consume_key(Modifiers::NONE, key)) {
                        ui.scroll_with_delta(egui::vec2(0.0, delta));
                    }
                }
                return;
            }
            if chat.transcript.is_empty() && chat.partial.is_empty() {
                ui.label(if chat.claude {
                    "Claude receives your messages and any summary you choose to send."
                } else {
                    "Ask about MIDI Evil. No song or audio is attached."
                });
            }
            for (index, turn) in chat.transcript.iter().enumerate() {
                if chat.reading.is_some_and(|selected| selected != index) {
                    continue;
                }
                if let (Some(question), Some(answer)) =
                    (chat.questions.get(index), chat.answer(index))
                {
                    if chat.reading.is_none() {
                        ui.strong("You");
                        ui.add(egui::Label::new(question).wrap());
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(format!("Assistant  /  Reply {}", index + 1));
                        if available && ui.button(format!("Copy reply {}", index + 1)).clicked() {
                            copy = Some(index);
                        }
                    });
                    if let Some((language, text)) = chat.snippet() {
                        render_answer(ui, vec![Block::Code { language, text }]);
                        if ui.button("Copy code").clicked() {
                            copy_code = Some(text)
                        }
                    } else {
                        render_answer(ui, blocks(answer));
                        if available {
                            for reference in markdown::references(answer) {
                                if ui.link(format!("Open  {reference}")).clicked() {
                                    source = Some(reference)
                                }
                            }
                        }
                    }
                } else {
                    ui.label(turn);
                }
                ui.separator();
            }
            if !chat.partial.is_empty() {
                ui.strong("Assistant (in progress)");
                ui.label(&chat.partial);
            }
            if available {
                let page = ui.clip_rect().height() * 0.8;
                if ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::PageUp)) {
                    ui.scroll_with_delta(egui::vec2(0.0, page));
                } else if ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::PageDown)) {
                    ui.scroll_with_delta(egui::vec2(0.0, -page));
                }
            }
        });
        if available && let Some(index) = chat.reading {
            let modifier = if cfg!(target_os = "macos") {
                "Cmd"
            } else {
                "Ctrl"
            };
            ui.label(format!(
                "F2 copy {}   ·   {modifier}+PgUp/PgDn replies   ·   PgUp/PgDn scroll",
                if chat.code.is_some() { "code" } else { "reply" }
            ));
            if ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F2)) {
                if let Some((_, text)) = chat.snippet() {
                    copy_code = Some(text)
                } else {
                    copy = Some(index);
                }
            }
        }
        if let Some(reference) = source {
            self.chat
                .sources(std::env::current_dir().ok(), Some(&reference), 0);
            self.copy_notice = None;
            ui.ctx().request_repaint();
            return self.chat.library.as_ref().map(|view| {
                if view.busy() {
                    format!("Opening {reference}")
                } else {
                    view.instructions()
                }
            });
        }
        let target = copy_code.map(|text| (text, "Code".to_owned())).or_else(|| {
            let index = copy?;
            Some((chat.answer(index)?, format!("Reply {}", index + 1)))
        });
        if let Some((text, label)) = target {
            ui.ctx().copy_text(text.to_owned());
            let message = format!("{label} sent to clipboard");
            self.copy_notice = Some((message.clone(), ui.input(|input| input.time) + 2.0));
            ui.ctx().request_repaint();
            return Some(message);
        }
        changed.then(|| chat.position().unwrap_or_else(|| "All replies".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::test_harness::*;
    use eframe::egui::{Key, Modifiers};

    #[test]
    fn enter_on_previous_file_does_not_also_open_a_preview() {
        let mut harness = Harness::new(project_with(&[&[]]));
        harness.key(plain(Key::F8));
        harness.app.chat.chat.record("q".into(), "src/lib.rs");
        harness.key(press(Key::L, Modifiers::COMMAND));
        harness.run(vec![]);
        harness.key(plain(Key::Tab));
        harness.run(vec![]);
        harness.key(plain(Key::Enter));
        assert!(
            harness
                .app
                .chat
                .chat
                .library
                .as_ref()
                .unwrap()
                .instructions()
                .contains("Enter to open")
        );
    }

    #[test]
    fn source_navigation_returns_to_the_same_answer_without_sending() {
        let mut harness = Harness::new(project_with(&[&[]]));
        harness.key(plain(Key::F8));
        let chat = &mut harness.app.chat.chat;
        chat.record(
            "question".into(),
            "## Check\n- src/main.rs:9 and Cargo.toml",
        );
        chat.draft = "preserve".into();
        harness.key(press(Key::PageUp, Modifiers::COMMAND));
        harness.run(vec![]);
        harness.node("Open  src/main.rs:9");
        harness.key(press(Key::L, Modifiers::COMMAND));
        harness.run(vec![]);
        harness.node("Next file");
        harness.key(plain(Key::ArrowRight));
        harness.key(plain(Key::Escape));
        harness.run(vec![]);
        let chat = &harness.app.chat.chat;
        assert_eq!(chat.reading, Some(0));
        assert_eq!(chat.draft, "preserve");
        assert!(chat.library.is_none() && !chat.pending);
    }

    #[test]
    fn browsing_and_copying_leave_the_draft_intact_and_stop_at_a_preview() {
        let mut harness = Harness::new(project_with(&[&[]]));
        harness.key(plain(Key::F8));
        let chat = &mut harness.app.chat.chat;
        chat.draft.push_str("keep");
        for number in 1..=2 {
            chat.questions.push_back(format!("question {number}"));
            chat.transcript.push_back(format!(
                "You\nquestion {number}\n\nAssistant\n```rust\n\ttest{number}();\n```"
            ));
        }
        harness.run(vec![]);
        harness.key(press(Key::PageUp, Modifiers::COMMAND));
        assert_eq!(harness.app.chat.chat.reading, Some(1));
        harness.node("Older reply");
        harness.node("Copy reply 2");
        harness.run(vec![]);
        harness.click("Older reply");
        harness.run(vec![]);
        harness.node("Copy reply 1");
        harness.key(plain(Key::F2));
        assert_eq!(harness.app.chat.chat.draft, "keep");
        harness.click("Preview song summary");
        harness.key(press(Key::PageUp, Modifiers::COMMAND));
        assert_eq!(harness.app.chat.chat.reading, None);
        assert!(harness.app.chat.chat.attachment.is_some());
        assert!(!harness.app.chat.chat.pending);
    }
}
