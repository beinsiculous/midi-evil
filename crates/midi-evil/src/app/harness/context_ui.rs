use super::{Panel, bridge::Attachment};
use eframe::egui::{self, Key, Modifiers, Ui};

fn key(ui: &Ui, code: Key) -> bool {
    ui.input(|input|input.events.iter().any(|event| matches!(event,egui::Event::Key{key,pressed:true,repeat:false,modifiers,..} if *key==code && modifiers.is_none())))
}

impl Panel {
    pub(super) fn attachment_controls(
        &mut self,
        ui: &mut Ui,
        song_summary: impl FnOnce() -> String,
    ) {
        let chosen = self.chat.claude;
        ui.add_enabled_ui(!self.chat.pending, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (claude, label) in [(false, "Ask Codex"), (true, "Ask Claude")] {
                    if ui.radio(chosen == claude, label).clicked() && chosen != claude {
                        self.chat.clear_items();
                        self.copy_notice = None;
                        self.chat.select_reply(None);
                        std::mem::swap(&mut self.chat, &mut self.other);
                        self.focus_message = true;
                        return;
                    }
                }
                if self.chat.pending {
                    return;
                }
                if self.chat.attachment.is_some() {
                    let label = if self.chat.excerpt().is_some() {
                        "Remove source"
                    } else if self.chat.has_selection() {
                        "Remove diagnostics"
                    } else {
                        "Remove summary"
                    };
                    if ui.button(label).clicked() || key(ui, Key::F7) {
                        self.chat.remove_item();
                        self.focus_message = true;
                        return;
                    }
                }
                if !self.chat.has_state()
                    && !self.chat.editing()
                    && (ui.button("Preview song summary").clicked() || key(ui, Key::F10))
                {
                    self.chat.select_reply(None);
                    if let Err(error) = self.chat.add_item(Attachment {
                        selection: None,
                        summary: song_summary(),
                        png_hex: None,
                    }) {
                        self.chat.error = Some(error);
                    }
                    self.focus_message = true;
                }
            });
        });
    }

    pub(super) fn show_item(&mut self, ui: &mut Ui, size: egui::Vec2) -> Option<String> {
        let chat = &mut self.chat;
        chat.context
            .resize(size.x, size.y, ui.ctx().pixels_per_point());
        let item = chat.attachment.as_ref()?;
        let status = if chat.active_reviewed() {
            "reviewed"
        } else if !chat.context.complete() {
            "Review from the top with Page Down"
        } else if chat.combined() {
            "F2 to mark reviewed"
        } else {
            "Ready to send"
        };
        let heading = format!(
            "{} · {} · {status}",
            if item.selection.is_none() {
                "Song snapshot"
            } else {
                item.label()
            },
            item.size()
        );
        let label = ui.strong(&heading);
        let current = (chat.claude, chat.context.revision);
        let mut area = egui::ScrollArea::vertical().id_salt("context-item");
        if self.shown_item.replace(current) != Some(current) {
            area = area.vertical_scroll_offset(0.);
        }
        let output = area
            .max_height((size.y - 365.).clamp(50., 340.))
            .show(ui, |ui| {
                let page = ui.clip_rect().height() * 0.8;
                for (key, delta) in [(Key::PageUp, page), (Key::PageDown, -page)] {
                    if ui.input_mut(|input| input.consume_key(Modifiers::NONE, key)) {
                        ui.scroll_with_delta(egui::vec2(0., delta));
                    }
                }
                ui.add(
                    egui::Label::new(egui::RichText::new(item.preview_text().as_ref()).monospace())
                        .wrap(),
                );
            });
        let complete = chat.context.complete();
        if ui.clip_rect().contains_rect(label.rect)
            && ui.clip_rect().contains_rect(output.inner_rect)
        {
            chat.context.show_range(
                output.state.offset.y,
                output.state.offset.y + output.inner_rect.height(),
                output.content_size.y,
            );
        }
        if complete != chat.context.complete() {
            if chat.error == Some("Review every page of this item first.") {
                chat.error = None;
            }
            ui.ctx().request_repaint();
        }
        if chat.combined() {
            let revision = chat.context.revision;
            ui.horizontal_wrapped(|ui| {
                if ui.button("Next item (F1)").clicked() || key(ui, Key::F1) {
                    chat.next_item();
                } else if ui.button("Mark reviewed (F2)").clicked() || key(ui, Key::F2) {
                    chat.review_item();
                }
            });
            if chat.context.revision != revision {
                self.focus_message = true;
                ui.ctx().request_repaint();
                return Some(format!("Preview {}", chat.attachment.as_ref()?.label()));
            }
        }
        None
    }

    pub(super) fn send_control(&self, ui: &mut Ui, active: bool, enter: bool) -> bool {
        let chat = &self.chat;
        let combined;
        let label = if chat.combined() {
            combined = format!("Send with {}", chat.names().replace("State", "Song"));
            &combined
        } else if let Some(source) = chat.excerpt() {
            if source.propose {
                "Request edit"
            } else {
                "Send with source"
            }
        } else if chat.has_selection() {
            "Send with diagnostics"
        } else if chat.attachment.is_some() {
            "Send with summary"
        } else {
            "Send"
        };
        let enabled = active
            && !chat.draft.trim().is_empty()
            && chat.approved()
            && !self.document_changed
            && (chat.attachment.is_none() || chat.context.complete());
        let button = ui.add_enabled(enabled, egui::Button::new(label).wrap());
        let shortcut = chat.attachment.is_some()
            && ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::Enter));
        enabled
            && (chat.attachment.is_none() || ui.clip_rect().contains_rect(button.rect))
            && (button.clicked() || (enter && chat.attachment.is_none()) || shortcut)
    }
}
