//! Native development conversation. Song context is limited to an optional text preview.

mod bridge;
mod checked_file;
#[cfg(unix)]
mod commands;
#[cfg(unix)]
mod control;
#[cfg(unix)]
mod edits;
mod library;
mod library_ui;
mod markdown;
mod proposal;
mod reader;
mod replies;
mod snapshot;
mod source;
mod test_runner;

use super::StudioApp;
use crate::accessibility::Accessible;
use eframe::egui::{self, Key};

pub(super) struct Panel {
    chat: bridge::Chat,
    /// The assistant not shown. Its draft and conversation wait here, and nothing crosses over.
    other: bridge::Chat,
    /// Where a terminal session's tool server reaches the application, when it listens.
    #[cfg(unix)]
    control: Option<control::Control>,
    #[cfg(unix)]
    listening_was_tried: bool,
    #[cfg(unix)]
    revisions: commands::Revisions,
    pub(super) open: bool,
    previous: Option<egui::Id>,
    focus_message: bool,
    copy_notice: Option<(String, f64)>,
    held: std::collections::HashSet<Key>,
}

impl Default for Panel {
    fn default() -> Self {
        let mut other = bridge::Chat::default();
        other.claude = true;
        Self {
            chat: bridge::Chat::default(),
            other,
            #[cfg(unix)]
            control: None,
            #[cfg(unix)]
            listening_was_tried: false,
            #[cfg(unix)]
            revisions: Default::default(),
            open: false,
            previous: None,
            focus_message: false,
            copy_notice: None,
            held: Default::default(),
        }
    }
}

impl StudioApp {
    pub(super) fn chat_panel(&mut self, context: &egui::Context) -> bool {
        let panel = &mut self.chat;
        if panel.chat.pending {
            context.request_repaint_after(std::time::Duration::from_millis(50));
        }
        if panel.chat.poll() && panel.open {
            panel.focus_message = true;
            self.announcer.announce(panel.chat.error.unwrap_or(
                if matches!(panel.chat.library, Some(library::Library::Review(_))) {
                    "Checking proposed replacement"
                } else if panel.chat.transcript.is_empty() {
                    "Conversation reset"
                } else {
                    "Reply received"
                },
            ));
        }
        // An auto-repeat after closing still belongs to the composer until key-up.
        if !panel.held.is_empty() {
            context.input_mut(|input| {
                if !input.focused {
                    panel.held.clear();
                }
                // egui-winit emits the printable text just after its key event.
                let mut suppress_text = false;
                input.events.retain(|event| {
                    if let egui::Event::Key { key, pressed, .. } = event {
                        suppress_text = false;
                        if !pressed {
                            panel.held.remove(key);
                        } else if !panel.open && panel.held.contains(key) {
                            suppress_text = true;
                            return false;
                        }
                    } else if matches!(event, egui::Event::Text(_))
                        && std::mem::take(&mut suppress_text)
                    {
                        return false;
                    }
                    true
                });
                if !panel.open {
                    input.keys_down.retain(|key| !panel.held.contains(key));
                }
            });
        }
        if self.question_holds_the_application() || self.popup_or_window_open(context) {
            self.chat.copy_notice = None;
            self.chat.chat.select_reply(None);
            if !matches!(self.chat.chat.library, Some(library::Library::Review(_))) {
                self.chat.chat.library = None;
            }
            self.chat.chat.hide_attachment();
            self.chat.open = false;
            self.chat.previous = None;
            return false;
        }
        let toggle = context.input(|input| input.events.iter().any(|event| matches!(event,
            egui::Event::Key {key:Key::F8,pressed:true,repeat:false,modifiers,..} if modifiers.is_none() && !self.chat.held.contains(&Key::F8))));
        let panel = &mut self.chat;
        if !panel.open && !toggle {
            return false;
        }
        if panel.open
            && !panel.chat.saving_source()
            && (toggle
                || panel.chat.library.is_none()
                    && context.input(|input| input.key_pressed(Key::Escape)))
        {
            panel.open = false;
        } else {
            if !panel.open {
                panel.previous = context.memory(|memory| memory.focused());
                panel.open = true;
                panel.focus_message = true;
            }
            let pending = panel.chat.pending;
            let announcement = panel.show(context,self.project_path.as_deref(), || {
                let project = &self.project;
                let shown = crate::piano_roll::sequence_context(project, &self.roll, self.document);
                let mut summary = format!(
                    "Initial tempo {} BPM, {} tempo changes. Meter {}/{}. {} ticks per quarter.\nTracks: {}. Patterns: {}.",
                    project.tempo_bpm, project.tempo_changes.len(), project.beats_per_bar,
                    project.beat_unit, project.ticks_per_quarter, project.tracks.len(), project.patterns.len()
                );
                if let Some(track) = project.tracks.get(shown.track) {
                    let sequence = if shown.pattern.is_some() { "pattern" } else { "timeline" };
                    let notes = crate::piano_roll::sequence_notes(project, shown);
                    let selected = self.roll.cursor.selection(shown).notes().len();
                    summary.push_str(&format!(
                        "\nPiano roll: track {} ({}), {sequence}. Notes selected: {selected} of {}.",
                        shown.track + 1, if track.muted { "muted" } else { "unmuted" }, notes.len()
                    ));
                }
                summary
            });
            if let Some(message) = announcement {
                self.announcer.announce(message);
            }
            if pending
                && !panel.chat.pending
                && let Some(error) = panel.chat.error
            {
                self.announcer.announce(error);
            }
        }
        if !panel.open {
            panel.copy_notice = None;
            panel.chat.select_reply(None);
            panel.chat.library = None;
            panel.chat.hide_attachment();
            context.request_repaint();
        }
        // Performance views read held keys independently of command dispatch.
        context.input_mut(|input| {
            panel.held.extend(input.keys_down.drain());
            input.events.retain(|event| {
                !matches!(
                    event,
                    egui::Event::Text(_)
                        | egui::Event::Paste(_)
                        | egui::Event::Key { .. }
                        | egui::Event::Copy
                        | egui::Event::Cut
                        | egui::Event::Ime(_)
                )
            });
        });
        true
    }
}

impl Panel {
    /// Starts listening for a terminal session, the first time it is called. Failing to is
    /// said once and never stops the application, which is whole without it.
    #[cfg(unix)]
    pub(super) fn listen_once(&mut self, context: &egui::Context) {
        if std::mem::replace(&mut self.listening_was_tried, true) {
            return;
        }
        let context = context.clone();
        match control::Control::start(move || context.request_repaint()) {
            Ok(Some(control)) => self.control = Some(control),
            Ok(None) => eprintln!(
                "Session control is off: no XDG_RUNTIME_DIR, or another copy already listens."
            ),
            Err(error) => eprintln!("Session control is off: {error}"),
        }
    }

    pub(super) fn restore_focus(&mut self, context: &egui::Context) {
        if !self.open
            && let Some(previous) = self.previous.take()
        {
            context.memory_mut(|memory| memory.request_focus(previous));
        }
    }

    fn show(
        &mut self,
        context: &egui::Context,
        path: Option<&std::path::Path>,
        song_summary: impl FnOnce() -> String,
    ) -> Option<String> {
        let mut announcement = None;
        let size = context.content_rect().size();
        let modal = egui::Modal::new(egui::Id::new("development-chat")).show(context, |ui| {
            ui.set_width((size.x - 48.0).clamp(160.0, 540.0));
            ui.heading("Harness");
            let now = ui.input(|input| input.time);
            ui.label(
                self.copy_notice
                    .as_ref()
                    .filter(|(_, until)| now < *until)
                    .map_or(
                        if self.chat.library.is_some() {
                            "Esc back   ·   F8 close chat"
                        } else {
                            "Development chat   ·   F8 or Esc to close"
                        },
                        |(message, _)| message.as_str(),
                    ),
            );
            if self.library_ui(ui, path, &mut announcement) {
                return;
            }
            // Only the shown chat is polled, so the choice waits for its reply.
            let chosen = self.chat.claude;
            ui.add_enabled_ui(!self.chat.pending, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (claude, label) in [(false, "Ask Codex"), (true, "Ask Claude")] {
                        if ui.radio(chosen == claude, label).clicked() && chosen != claude {
                            self.chat.attachment = None;
                            self.copy_notice = None;
                            self.chat.select_reply(None);
                            std::mem::swap(&mut self.chat, &mut self.other);
                            self.focus_message = true;
                        }
                    }
                    if self.chat.attachment.is_some() {
                        if ui
                            .button(if self.chat.excerpt().is_some() {
                                "Remove source"
                            } else {
                                "Remove summary"
                            })
                            .clicked()
                        {
                            self.chat.attachment = None;
                        }
                    } else if ui.button("Preview song summary").clicked() {
                        self.chat.select_reply(None);
                        self.chat.attachment = Some(bridge::Attachment {
                            source: None,
                            summary: song_summary(),
                            png_hex: None,
                        });
                    }
                });
            });
            let claude = self.chat.claude;
            ui.separator();
            announcement = self.transcript(ui, size.y);
            if self.chat.library.is_some() {
                return;
            }
            let active = !self.chat.pending;
            if !active {
                let shortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, Key::Period);
                let label = format!("Cancel request ({})", context.format_shortcut(&shortcut));
                if ui.button(label).clicked()
                    || ui.input_mut(|input| input.consume_shortcut(&shortcut))
                {
                    self.chat.cancel();
                    self.focus_message = true;
                    context.request_repaint();
                }
            }
            if let Some(error) = self.chat.error {
                ui.label(error);
            }
            let edit = ui
                .add_enabled(
                    active,
                    // Each chat's own id, so undo never brings one's draft into the other.
                    egui::TextEdit::singleline(&mut self.chat.draft)
                        .id_salt(("harness-message", claude))
                        .desired_width(f32::INFINITY)
                        .hint_text("Ask about MIDI Evil"),
                )
                .named("Harness message");
            if edit.changed() {
                self.chat.recall_depth = 0;
            }
            if active && self.focus_message {
                edit.request_focus();
                self.focus_message = false;
            }
            let enter = edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            ui.horizontal_wrapped(|ui| {
                let send = if let Some(source) = self.chat.excerpt() {
                    if source.propose {
                        "Request edit"
                    } else {
                        "Send with source"
                    }
                } else if self.chat.attachment.is_some() {
                    "Send with summary"
                } else if self.chat.error.is_some() {
                    "Retry"
                } else {
                    "Send"
                };
                if ui
                    .add_enabled(
                        active && !self.chat.draft.trim().is_empty(),
                        egui::Button::new(send),
                    )
                    .clicked()
                    || (enter && self.chat.attachment.is_none())
                    || (active
                        && self.chat.excerpt().is_some()
                        && ui.input_mut(|input| {
                            input.consume_key(egui::Modifiers::COMMAND, Key::Enter)
                        }))
                {
                    self.copy_notice = None;
                    self.chat.send(false);
                    context.request_repaint();
                    self.focus_message = true;
                }
                if ui
                    .add_enabled(active, egui::Button::new("Reset chat"))
                    .clicked()
                {
                    self.copy_notice = None;
                    self.chat.send(true);
                    self.focus_message = true;
                }
                let depth = self.chat.recall_depth;
                if active && (self.chat.draft.is_empty() || depth > 0) {
                    let older = if depth == 0 {
                        "Edit last question"
                    } else {
                        "Older question"
                    };
                    let newer = if depth == 1 {
                        "Blank message"
                    } else {
                        "Newer question"
                    };
                    let target = if depth < self.chat.questions.len() && ui.button(older).clicked()
                    {
                        Some(depth + 1)
                    } else if depth > 0 && ui.button(newer).clicked() {
                        Some(depth - 1)
                    } else {
                        None
                    };
                    if let Some(question) = target.and_then(|target| self.chat.recall(target)) {
                        self.chat.draft = question;
                        self.focus_message = true;
                    }
                }
                if ui.button("Close chat").clicked() {
                    self.open = false;
                }
            });
        });
        context.accesskit_node_builder(modal.response.id, |node| {
            node.set_role(egui::accesskit::Role::Dialog);
            node.set_label("Harness");
        });
        announcement
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_harness::*;
    use eframe::egui::{self, Key};

    #[test]
    fn cancelling_keeps_the_message_and_returns_focus_without_closing_chat() {
        let mut harness = Harness::new(project_with(&[&[]]));
        harness.run(vec![plain(Key::F8)]);
        let chat = &mut harness.app.chat.chat;
        chat.draft.push_str("retry");
        chat.pending = true;
        chat.partial.push_str("incomplete");
        harness.run(vec![press(Key::Period, egui::Modifiers::COMMAND)]);
        harness.run(vec![]);
        let panel = &harness.app.chat;
        assert!(panel.open && !panel.chat.pending && panel.chat.partial.is_empty());
        assert_eq!(panel.chat.draft, "retry");
        assert!(harness.context.text_edit_focused());
    }

    #[test]
    fn chat_owns_text_transport_and_delete_then_restores_the_roll() {
        let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
        harness.focus_roll();
        harness.run(vec![plain(Key::F8)]);
        harness.run(vec![]);
        assert!(harness.context.text_edit_focused());
        harness.node("Harness message");
        harness.run(vec![
            plain(Key::Space),
            egui::Event::Text("a question".into()),
            plain(Key::Delete),
        ]);
        assert_eq!(harness.app.chat.chat.draft, "a question");
        assert_eq!(harness.notes(0).len(), 1);
        assert!(!harness.transport_started_then_stopped());
        harness.run_holding(vec![plain(Key::A)]);
        assert!(!harness.context.input(|input| input.key_down(Key::A)));
        harness.run(vec![plain(Key::Escape)]);
        harness.run_holding(vec![
            repeat(Key::A),
            egui::Event::Text("a".into()),
            plain(Key::B),
            egui::Event::Text("b".into()),
        ]);
        harness.context.input(|input| {
            assert!(!input.events.contains(&egui::Event::Text("a".into())));
            assert!(input.events.contains(&egui::Event::Text("b".into())));
        });
        assert!(!harness.context.input(|input| input.key_down(Key::A)));
        harness.run(vec![release(Key::A)]);
        harness.run(vec![]);
        assert!(harness.roll_focused());
    }

    #[test]
    fn song_preview_is_private_until_confirmed_and_stays_with_one_chat() {
        let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
        harness.key(plain(Key::F8));
        harness.run(vec![egui::Event::Text("question".into())]);
        assert!(harness.app.chat.chat.attachment.is_none());
        harness.click("Preview song summary");
        harness.run(vec![]);
        let snapshot = harness.app.chat.chat.attachment.as_ref().unwrap();
        assert!(snapshot.png_hex.is_none());
        let text = snapshot.summary.clone();
        assert!(text.is_ascii() && text.len() <= 1024);
        assert!(text.contains("Notes selected: 0 of 1"));
        assert!(!text.contains("Keys") && !text.contains("Track 1"));
        harness.app.project.tempo_bpm += 1.0;
        harness.run(vec![]);
        harness.node("Send with summary");
        let message = harness.node("Harness message").0;
        harness.action(message, egui::accesskit::Action::Focus, None);
        harness.key(plain(Key::Enter));
        assert_eq!(
            harness.app.chat.chat.attachment.as_ref().unwrap().summary,
            text
        );
        assert!(!harness.app.chat.chat.pending);
        harness.click("Ask Claude");
        assert!(harness.app.chat.chat.attachment.is_none());
        assert!(harness.app.chat.other.attachment.is_none());
        harness.run(vec![]);
        harness.click("Preview song summary");
        harness.key(plain(Key::Escape));
        assert!(harness.app.chat.chat.attachment.is_none());
    }

    #[test]
    fn recall_edits_only_the_chosen_assistants_question_without_sending() {
        let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
        harness.key(plain(Key::F8));
        harness.app.chat.chat.questions.push_back("first".into());
        harness.click("Ask Claude");
        harness.app.chat.chat.questions.push_back("older".into());
        harness.app.chat.chat.questions.push_back("second".into());
        harness.run(vec![]);
        harness.click("Edit last question");
        harness.run(vec![]);
        assert!(harness.context.text_edit_focused());
        assert_eq!(harness.app.chat.chat.draft, "second");
        harness.click("Older question");
        assert_eq!(harness.app.chat.chat.draft, "older");
        harness.run(vec![]);
        harness.click("Newer question");
        assert_eq!(harness.app.chat.chat.draft, "second");
        harness.run(vec![]);
        harness.click("Blank message");
        assert!(harness.app.chat.chat.draft.is_empty());
        harness.run(vec![]);
        assert!(!harness.app.chat.chat.pending);
        harness.click("Ask Codex");
        harness.run(vec![]);
        harness.click("Edit last question");
        assert_eq!(harness.app.chat.chat.draft, "first");
    }

    #[test]
    fn each_assistant_keeps_its_own_draft_and_conversation() {
        let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
        harness.focus_roll();
        harness.key(plain(Key::F8));
        harness.run(vec![egui::Event::Text("for codex".into())]);
        harness.app.chat.chat.transcript.push_back("private".into());
        harness.click("Ask Claude");
        harness.run(vec![]);
        let chat = &harness.app.chat.chat;
        assert!(chat.claude && chat.draft.is_empty() && chat.transcript.is_empty());

        let message = harness.node("Harness message").0;
        harness.action(message, egui::accesskit::Action::Focus, None);
        harness.run(vec![press(Key::Z, CONTROL)]);
        assert!(harness.app.chat.chat.draft.is_empty());
        harness.run(vec![egui::Event::Text("for claude".into())]);
        assert_eq!(harness.app.chat.chat.draft, "for claude");
        harness.click("Reset chat");
        assert!(harness.app.chat.chat.claude && harness.app.chat.chat.draft.is_empty());

        harness.app.chat.chat.pending = true;
        harness.run(vec![]);
        assert!(!harness.enabled("Ask Codex"));
        harness.app.chat.chat.pending = false;
        harness.run(vec![]);
        harness.click("Ask Codex");
        let chat = &harness.app.chat.chat;
        assert!(!chat.claude && chat.draft == "for codex" && chat.transcript.len() == 1);
        assert_eq!(harness.notes(0).len(), 1);
    }

    #[test]
    fn choosing_the_other_assistant_puts_the_first_typed_character_in_its_message() {
        let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
        harness.key(plain(Key::F8));
        harness.run(vec![egui::Event::Text("for codex".into())]);
        harness.click("Ask Claude");
        harness.run(vec![egui::Event::Text("p".into())]);
        assert_eq!(harness.app.chat.chat.draft, "p");
        assert_eq!(harness.app.chat.other.draft, "for codex");

        // The keyboard goes on from the message, and Enter on a choice is not Enter in the
        // message it moves to: a waiting draft is not sent.
        harness.key(plain(Key::Tab));
        assert!(!harness.context.text_edit_focused());
        let codex = harness.node("Ask Codex").0;
        harness.action(codex, egui::accesskit::Action::Focus, None);
        harness.key(plain(Key::Enter));
        harness.run(vec![]);
        let panel = &harness.app.chat;
        assert!(!panel.chat.claude && !panel.chat.pending && !panel.other.pending);
        assert_eq!(panel.chat.draft, "for codex");
        assert!(harness.context.text_edit_focused());
        harness.run(vec![egui::Event::Text("!".into())]);
        assert_eq!(harness.app.chat.chat.draft, "for codex!");
        assert_eq!(harness.app.chat.other.draft, "p");
    }
}
