use super::{
    Panel,
    directory::{Directory, Tool},
    snapshot::Scope,
};
use eframe::egui::{self, Key, Ui};
use std::path::Path;

#[derive(Default)]
pub(super) struct Navigator {
    pub menu: Option<Directory>,
    ready: Option<(egui::Vec2, f32)>,
    waiting: bool,
    pub opened_library: bool,
    pub request_sessions: bool,
    pointer_deadline: f64,
}
fn key(ui: &Ui, code: Key, repeat: bool) -> bool {
    ui.input(|input| {
        input.events.iter().any(|event| {
            matches!(event,
                egui::Event::Key { key, pressed: true, repeat: held, modifiers, .. }
                    if *key == code && (repeat || !*held) && modifiers.is_none()
            )
        })
    })
}

impl Panel {
    pub(super) fn directory_ui(
        &mut self,
        ui: &mut Ui,
        path: Option<&Path>,
        announcement: &mut Option<String>,
        song: &mut Option<impl FnOnce() -> String>,
    ) -> bool {
        if self.chat.pending
            || self.chat.library.is_some()
            || self.sessions.menu.is_some()
            || self.chat.next_recovery.is_some()
        {
            return false;
        }
        let size = (ui.ctx().content_rect().size(), ui.ctx().pixels_per_point());
        let shortcut = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, Key::K);
        let toggle = ui.input_mut(|input| {
            let held = input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Key {
                        key: Key::K,
                        repeat: true,
                        ..
                    }
                )
            });
            input.consume_shortcut(&shortcut) && !held
        });
        let mut changed = false;
        if self.navigator.menu.is_none() {
            if !toggle
                && !ui
                    .button(format!(
                        "Open tools ({})",
                        ui.ctx().format_shortcut(&shortcut)
                    ))
                    .clicked()
            {
                return false;
            }
            self.navigator.menu = Some(Directory::new(
                &self.chat,
                std::env::current_dir().ok(),
                false,
            ));
            self.navigator.ready = None;
            changed = true;
        } else if toggle || key(ui, Key::Escape, false) || !ui.input(|input| input.focused) {
            self.navigator = Navigator::default();
            self.focus_message = true;
            ui.ctx().request_repaint();
            return true;
        }
        let Some(menu) = self.navigator.menu.as_mut() else {
            return false;
        };
        if key(ui, Key::ArrowUp, true) {
            menu.step(-1);
            changed = true;
        } else if key(ui, Key::ArrowDown, true) {
            menu.step(1);
            changed = true;
        } else if key(ui, Key::Home, false) {
            menu.step(isize::MIN);
            changed = true;
        } else if key(ui, Key::End, false) {
            menu.step(isize::MAX);
            changed = true;
        }
        ui.strong(menu.heading(&self.chat));
        let source = format!("Source  {}", menu.source());
        ui.add(egui::Label::new(&source).truncate())
            .on_hover_text(source);
        ui.label(format!(
            "{} of {}    Up / Down to choose",
            menu.index + 1,
            menu.entries.len()
        ));
        let count = ((size.0.y - 345.) / 30.).clamp(1., 10.) as usize;
        let mut complete = false;
        let mut focused = false;
        for index in menu.rows(count) {
            let selected = menu.index == index;
            let label = menu.entries[index].label(false);
            let button = ui.add_sized(
                [ui.available_width(), 24.],
                egui::Button::new(if selected {
                    format!(">  {label}")
                } else {
                    label
                })
                .selected(selected),
            );
            focused |= button.has_focus();
            if selected {
                complete = ui.clip_rect().contains_rect(button.rect);
            }
            if button.clicked() {
                menu.index = index;
                changed = true;
            }
        }
        let tool = menu.selected();
        let reason = if tool == Tool::Sessions && !self.chat.can_switch(&self.other) {
            Some("Finish both conversations and remove attachments first.")
        } else {
            tool.blocked(&self.chat)
        };
        let help = reason.unwrap_or_else(|| tool.help());
        let description = ui.label(help);
        complete &= ui.clip_rect().contains_rect(description.rect);
        let ready = complete && !changed && self.navigator.ready == Some(size) && reason.is_none();
        let open = ui.add_enabled(ready, egui::Button::new("Open selected (Enter)"));
        if !complete {
            ui.label("Enlarge window to review.");
        }
        let back = ui.button("Back to chat (Esc)");
        if changed {
            *announcement = Some(format!(
                "{} of {}. {}. {help}",
                menu.index + 1,
                menu.entries.len(),
                tool.label(false)
            ));
        }
        let released = self.held.is_empty()
            && ui.input(|input| !input.pointer.any_down() && input.keys_down.is_empty());
        if changed || !complete || !released && self.navigator.ready != Some(size) {
            self.navigator.ready = None;
        }
        if released && complete {
            self.navigator.ready = Some(size);
        }
        if released && !ready && reason.is_none() && complete {
            ui.ctx().request_repaint();
        }
        if back.clicked() {
            self.navigator = Navigator::default();
            self.focus_message = true;
            ui.ctx().request_repaint();
        } else if ready
            && ui.clip_rect().contains_rect(open.rect)
            && (open.clicked() || (!focused && !back.has_focus() && key(ui, Key::Enter, false)))
        {
            let root = std::env::current_dir().ok();
            let mut request_sessions = false;
            if menu.current(&self.chat, &root) {
                match tool {
                    Tool::Sessions => request_sessions = true,
                    Tool::State => {
                        if let Some(capture) = song.take() {
                            self.stage_song(capture());
                        }
                    }
                    Tool::Window | Tool::Scene => {}
                    _ => {
                        let bytes = self.chat.draft.len();
                        let scope = Scope {
                            app: "midi-evil",
                            project: path.map(Path::to_owned),
                        };
                        // Keep the original request path for identity checks after a move.
                        let requested = if tool == Tool::Files {
                            root
                        } else {
                            Some(".".into())
                        };
                        tool.open_library(
                            &mut self.chat,
                            &mut self.other,
                            requested,
                            scope,
                            bytes,
                            0,
                        );
                    }
                }
            } else {
                self.chat.error = Some("Project changed. Reopen tools.");
            }
            let pointer_deadline = if open.clicked_by(egui::PointerButton::Primary) {
                ui.input(|input| input.time)
                    + ui.ctx()
                        .options(|options| options.input_options.max_double_click_delay)
            } else {
                0.0
            };
            self.navigator = Navigator {
                waiting: true,
                request_sessions,
                pointer_deadline,
                opened_library: self.chat.library.is_some(),
                ..Default::default()
            };
            self.focus_message = true;
            *announcement = Some(format!("{} selected. No message sent.", tool.label(false)));
            ui.ctx().request_repaint();
        }
        true
    }
    pub(super) fn wait_for_release(&mut self, ui: &mut Ui) -> bool {
        if !self.navigator.waiting {
            return false;
        }
        // chat_panel drains egui keys after each frame. A repeat can arrive
        // after several empty frames while the original press is still held.
        let remaining = self.navigator.pointer_deadline - ui.input(|input| input.time);
        if remaining > 0.0 {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(remaining));
        } else if self.held.is_empty()
            && ui.input(|input| input.keys_down.is_empty() && !input.pointer.any_down())
        {
            self.navigator.waiting = false;
            ui.ctx().request_repaint();
        }
        ui.label("Opening selection…");
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::test_harness::*;
    use eframe::egui::{self, Key};
    #[test]
    fn compact_toolbar_routes_are_named_and_operable() {
        use super::super::library::Library;
        use super::Tool::*;
        for tool in [Git, Find, History, Files, Undo] {
            let mut harness = Harness::new(project_with(&[&[]]));
            harness.key(plain(Key::F8));
            harness.key(press(Key::K, egui::Modifiers::COMMAND));
            harness.run(vec![]);
            harness.click(&tool.label(false));
            harness.run(vec![]);
            harness.run(vec![]);
            if matches!(tool, Files | Undo) {
                assert!(harness.node("Open selected (Enter)").1.is_disabled());
                assert_eq!(
                    harness.app.chat.navigator.menu.as_ref().unwrap().selected(),
                    tool
                );
                continue;
            }
            harness.click("Open selected (Enter)");
            for _ in 0..7 {
                harness.run(vec![]);
            }
            harness.run(vec![egui::Event::Text("search".into())]);
            match tool {
                Git => assert!(
                    matches!(harness.app.chat.chat.library, Some(Library::Changes(_)))
                        || harness.app.chat.chat.error
                            == Some("Open a regular local Git worktree.")
                ),
                History => assert!(matches!(
                    harness.app.chat.chat.library,
                    Some(Library::History { .. })
                )),
                Find => assert!(
                    matches!(&harness.app.chat.chat.library, Some(Library::Find(query)) if query == "search")
                ),
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn held_enter_waits_for_release_before_opening_a_clean_session_chooser() {
        let mut harness = Harness::new(project_with(&[&[]]));
        harness.key(plain(Key::F8));
        harness.app.chat.chat.error = Some("Old error");
        harness.key(press(Key::K, egui::Modifiers::COMMAND));
        harness.key(plain(Key::End));
        harness.key(plain(Key::ArrowUp));
        harness.run_holding(vec![plain(Key::Enter)]);
        harness.run_holding(vec![]);
        harness.run_holding(vec![repeat(Key::Enter)]);
        assert!(harness.app.chat.navigator.waiting);
        assert!(harness.app.chat.sessions.menu.is_none());
        harness.run(vec![release(Key::Enter)]);
        harness.run(vec![]);
        harness.run(vec![]);
        assert!(harness.app.chat.sessions.menu.is_some());
        assert!(harness.app.chat.chat.error.is_none());
        harness.node("Switch (F1)");
    }

    #[test]
    fn directory_is_named_and_never_approves_a_command() {
        let mut harness = Harness::new(project_with(&[&[]]));
        harness.key(plain(Key::F8));
        harness.run(vec![egui::Event::Text("draft".into())]);
        #[cfg(not(target_os = "macos"))]
        harness.node("Open tools (Ctrl+K)");
        harness.key(press(Key::K, egui::Modifiers::COMMAND));
        harness.run(vec![]);
        harness.node("Open selected (Enter)");
        harness.key(plain(Key::ArrowDown));
        harness.key(plain(Key::ArrowDown));
        harness.key(plain(Key::ArrowDown));
        harness.run(vec![]);
        harness.key(plain(Key::Enter));
        harness.run(vec![]);
        harness.run(vec![]);
        assert!(
            matches!(&harness.app.chat.chat.library,Some(super::super::library::Library::Tests(tests)) if !tests.busy())
        );
        let Some(super::super::library::Library::Tests(tests)) = &harness.app.chat.chat.library
        else {
            unreachable!()
        };
        let direct = super::super::test_runner::Tests::preview(Some(".".into()));
        assert!(tests.roots.is_some() && tests.roots == direct.roots);
        harness.key(plain(Key::Escape));
        assert!(harness.app.chat.open);
        assert_eq!(harness.app.chat.chat.draft, "draft");
        assert!(!harness.app.chat.chat.pending);
    }
}
