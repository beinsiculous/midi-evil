//! Native development conversation. Audio and project data never enter the chat pipe.

mod bridge;
#[cfg(unix)]
mod commands;
#[cfg(unix)]
mod control;
#[cfg(unix)]
mod edits;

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
            held: Default::default(),
        }
    }
}

impl StudioApp {
    pub(super) fn chat_panel(&mut self, context: &egui::Context) -> bool {
        let panel = &mut self.chat;
        if panel.chat.poll() && panel.open {
            panel.focus_message = true;
            self.announcer.announce(panel.chat.error.unwrap_or(
                if panel.chat.transcript.is_empty() {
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
        if panel.open && (toggle || context.input(|input| input.key_pressed(Key::Escape))) {
            panel.open = false;
        } else {
            if !panel.open {
                panel.previous = context.memory(|memory| memory.focused());
                panel.open = true;
                panel.focus_message = true;
            }
            panel.show(context);
        }
        if !panel.open {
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

    fn show(&mut self, context: &egui::Context) {
        let size = context.content_rect().size();
        let modal = egui::Modal::new(egui::Id::new("development-chat")).show(context, |ui| {
            ui.set_width((size.x - 48.0).clamp(160.0, 540.0));
            ui.heading("Harness");
            ui.label("Read-only chat   ·   F8 or Esc to close");
            // Only the shown chat is polled, so the choice waits for its reply.
            let chosen = self.chat.claude;
            ui.add_enabled_ui(!self.chat.pending, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (claude, label) in [(false, "Ask Codex"), (true, "Ask Claude")] {
                        if ui.radio(chosen == claude, label).clicked() && chosen != claude {
                            std::mem::swap(&mut self.chat, &mut self.other);
                        }
                    }
                });
            });
            let claude = self.chat.claude;
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt(("harness-transcript", claude))
                .stick_to_bottom(true)
                .max_height((size.y - 220.0).clamp(64.0, 350.0))
                .show(ui, |ui| {
                    if self.chat.transcript.is_empty() {
                        ui.label(if claude {
                            "Claude sees only what you type here. It cannot read files, songs or audio."
                        } else {
                            "Ask about MIDI Evil. No song or audio is attached."
                        });
                    }
                    for turn in &self.chat.transcript {
                        ui.label(turn);
                        ui.separator();
                    }
                });
            let active = !self.chat.pending;
            if !active {
                ui.label("Waiting for reply…");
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
            if active && self.focus_message {
                edit.request_focus();
                self.focus_message = false;
            }
            let enter = edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            ui.horizontal_wrapped(|ui| {
                let send = if self.chat.error.is_some() {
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
                    || enter
                {
                    self.chat.send(false);
                    self.focus_message = true;
                }
                if ui
                    .add_enabled(active, egui::Button::new("Reset chat"))
                    .clicked()
                {
                    self.chat.send(true);
                    self.focus_message = true;
                }
                if active
                    && self.chat.draft.is_empty()
                    && !self.chat.last_question.is_empty()
                    && ui.button("Edit last question").clicked()
                {
                    self.chat.draft.clone_from(&self.chat.last_question);
                    self.focus_message = true;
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
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_harness::*;
    use eframe::egui::{self, Key};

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
    fn recall_edits_only_the_chosen_assistants_question_without_sending() {
        let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
        harness.key(plain(Key::F8));
        harness.app.chat.chat.last_question = "first".into();
        harness.click("Ask Claude");
        harness.app.chat.chat.last_question = "second".into();
        harness.run(vec![]);
        harness.click("Edit last question");
        harness.run(vec![]);
        assert!(harness.context.text_edit_focused());
        assert_eq!(harness.app.chat.chat.draft, "second");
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
}
