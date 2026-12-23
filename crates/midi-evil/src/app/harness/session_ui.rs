//! The composer is hidden while a local session decision owns keyboard input.
use super::Panel;
use eframe::egui::{self, Key, Ui};

#[derive(Default)]
pub(super) struct Sessions {
    pub document: Option<u64>,
    pub generation: u64,
    visible: Option<(egui::Vec2, f32)>,
    pub menu: Option<Menu>,
}

pub(super) enum Menu {
    Choose,
    Copy(String),
    Reset(String),
}

fn pressed(ui: &Ui, code: Key) -> bool {
    ui.input(|input|input.events.iter().any(|event|matches!(event,egui::Event::Key{key,pressed:true,repeat:false,modifiers,..} if *key==code&&modifiers.is_none())))
}

impl Panel {
    pub(super) fn bind_document(&mut self, document: u64) {
        if self
            .sessions
            .document
            .replace(document)
            .is_none_or(|previous| previous == document)
        {
            return;
        }
        self.navigator = Default::default();
        self.sessions.menu = None;
        self.sessions.generation += 1;
        self.formatter = None;
        for chat in [&mut self.chat, &mut self.other] {
            let draft = std::mem::take(&mut chat.draft);
            chat.change_project(draft);
        }
        self.staged_document = None;
        self.shown_item = None;
        self.focus_message = true;
    }

    pub(super) fn switch_session(&mut self) {
        if !self.chat.can_switch(&self.other) {
            self.chat.error = Some("Remove attachments and finish pending work before switching.");
            return;
        }
        self.copy_notice = None;
        self.chat.select_reply(None);
        std::mem::swap(&mut self.chat, &mut self.other);
        self.focus_message = true;
    }

    pub(super) fn session_ui(
        &mut self,
        ui: &mut Ui,
        path: Option<&std::path::Path>,
        announcement: &mut Option<String>,
    ) -> bool {
        if self.chat.pending || self.other.pending || self.chat.library.is_some() {
            return false;
        }
        let reset = pressed(ui, Key::F9);
        let size = (ui.ctx().content_rect().size(), ui.ctx().pixels_per_point());
        let mut opened = false;
        if self.sessions.menu.is_none() {
            if reset {
                self.begin_reset(path);
            } else if std::mem::take(&mut self.navigator.request_sessions)
                || ui.button("Sessions (F5)").clicked()
                || pressed(ui, Key::F5)
            {
                if !self.chat.can_switch(&self.other) {
                    self.chat.error = Some("Remove attachments before switching.");
                    return true;
                }
                self.sessions.menu = Some(Menu::Choose);
            } else if self.chat.next_recovery.is_some() {
                ui.label(
                    "Two parked drafts. F5 then F4 to recover before typing. F9 reviews reset.",
                );
                return true;
            } else {
                return false;
            }
            self.chat.error = None;
            opened = true;
            self.copy_notice = None;
            ui.ctx().request_repaint();
        }
        let project = project_name(path);
        let Some(menu) = &self.sessions.menu else {
            return false;
        };
        let (text, actions): (_, &[(Key, &str)]) = match menu {
            Menu::Choose => (
                self.chat.chooser(&self.other, &project, self.chat.reading),
                &[
                    (Key::F1, "Switch (F1)"),
                    (Key::F2, "Preview (F2)"),
                    (Key::F3, "Reuse (F3)"),
                    (Key::F4, "Recover (F4)"),
                ],
            ),
            Menu::Copy(message) => (
                self.other.transfer_preview(message),
                &[(Key::F3, "Copy to draft (F3)")],
            ),
            Menu::Reset(prompt) => (prompt.clone(), &[(Key::F6, "Confirm reset (F6)")]),
        };
        if opened {
            *announcement = Some(text.clone());
        }
        // Keep the close control and resize warning on screen even on a tiny display.
        let height = (size.0.y - 184.).max(32.);
        let area = egui::ScrollArea::vertical()
            .max_height(height)
            .show(ui, |ui| ui.add(egui::Label::new(&text).wrap()).rect);

        if let Some(reason) = self.chat.error {
            ui.label(reason);
        }
        let visible =
            area.inner_rect.contains_rect(area.inner) && ui.clip_rect().contains_rect(area.inner);
        if !visible {
            ui.label("Enlarge window to review.");
        }
        let ready = self.sessions.visible == Some(size);
        self.sessions.visible = visible.then_some(size);
        if !ready && visible {
            ui.ctx().request_repaint();
        }
        let mut key = None;
        ui.horizontal_wrapped(|ui| {
            for &(code, title) in actions {
                if code == Key::F4 && self.chat.recovery.is_none() {
                    continue;
                }
                let button = ui.add_enabled(visible && ready && !opened, egui::Button::new(title));
                if ready
                    && !opened
                    && visible
                    && ui.clip_rect().contains_rect(button.rect)
                    && (button.clicked() || pressed(ui, code))
                {
                    key = Some(code);
                }
            }
        });
        if ui.button("Cancel (Esc)").clicked() || pressed(ui, Key::Escape) {
            self.chat.error = None;
            self.sessions.menu = None;
        } else if let Some(key) = key {
            self.chat.error = None;
            let result = match (menu, key) {
                (Menu::Choose, Key::F1) => {
                    self.switch_session();
                    Ok(())
                }
                (Menu::Choose, Key::F2) => match self.chat.transfer(&self.other, self.chat.reading)
                {
                    Ok(message) => {
                        *announcement = Some(self.other.transfer_preview(&message));
                        self.sessions.visible = None;
                        self.sessions.menu = Some(Menu::Copy(message));
                        ui.ctx().request_repaint();
                        return true;
                    }
                    Err(reason) => Err(reason),
                },
                (Menu::Choose, Key::F3 | Key::F4) => self
                    .chat
                    .reuse(self.chat.reading, &self.chat.draft, key == Key::F4)
                    .map(|draft| {
                        self.chat.draft = draft;
                        if key == Key::F4 {
                            self.chat.recovered();
                        }
                    }),
                (Menu::Copy(message), Key::F3)
                    if self.chat.transfer(&self.other, self.chat.reading).as_ref()
                        == Ok(message) =>
                {
                    self.other.error = None;
                    self.other.draft = message.clone();
                    self.switch_session();
                    Ok(())
                }
                (Menu::Reset(prompt), Key::F6)
                    if *prompt == self.chat.reset_preview(&project, self.chat.draft.len()) =>
                {
                    self.chat.send(true);
                    self.sessions.generation += 1;
                    self.shown_item = None;
                    Ok(())
                }
                _ => Err("Session changed. Preview again."),
            };
            if let Err(reason) = result {
                self.chat.error = Some(reason);
                *announcement = Some(reason.into());
                ui.ctx().request_repaint();
                return true;
            }
            *announcement = Some(
                self.chat
                    .error
                    .unwrap_or("Session updated. No message sent.")
                    .into(),
            );
            self.sessions.menu = None;
        } else {
            return true;
        }
        self.focus_message = true;
        ui.ctx().request_repaint();
        true
    }
    pub(super) fn begin_reset(&mut self, path: Option<&std::path::Path>) {
        self.sessions.visible = None;
        self.sessions.menu = Some(Menu::Reset(
            self.chat
                .reset_preview(&project_name(path), self.chat.draft.len()),
        ));
    }
}

fn project_name(path: Option<&std::path::Path>) -> String {
    let source = std::env::current_dir()
        .map(|root| super::continuity::visible_path(&root))
        .unwrap_or_else(|_| "unavailable".into());
    let song = path
        .map(super::continuity::visible_path)
        .unwrap_or_else(|| "Unsaved song".into());
    format!("Song {song}\nSource {source}")
}
