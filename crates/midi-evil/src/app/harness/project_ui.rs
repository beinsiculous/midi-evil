use super::{explorer::Explorer, source::Viewer};
use crate::accessibility::Accessible;
use eframe::egui::{self, Key, Modifiers, Ui};

fn key(ui: &Ui, key: Key) -> bool {
    ui.input_mut(|input| input.consume_key(Modifiers::NONE, key))
}

pub(super) fn show(
    ui: &mut Ui,
    browser: &mut Explorer,
    opened: bool,
    updated: bool,
    focus_next: &mut bool,
    announcement: &mut Option<String>,
) -> bool {
    if browser.confirming() && ui.ctx().content_rect().height() < 300.0 {
        ui.strong("Enlarge the window to review project access.");
        return ui.button("Back to chat (Esc)").clicked();
    }
    ui.strong("Project files");
    let header = browser.header();
    let label = ui.add(egui::Label::new(egui::RichText::new(&header).monospace()).wrap());
    let mut changed = opened || updated;
    if browser.busy() {
        if ui.button("Cancel (F1)").clicked() || key(ui, Key::F1) {
            browser.cancel();
            changed = true;
        }
    } else if browser.confirming() {
        let visible = ui.clip_rect().contains_rect(label.rect);
        let response = ui.add_enabled(visible, egui::Button::new(browser.approval_label()));
        if !visible {
            ui.label("Enlarge window to review the operation.");
        }
        let pressed=ui.input(|input|input.events.iter().any(|event| matches!(event,
            egui::Event::Key{key:Key::F6,pressed:true,repeat:false,modifiers,..} if modifiers.is_none())));
        if !opened
            && !updated
            && visible
            && ui.clip_rect().contains_rect(response.rect)
            && (response.clicked() || pressed)
        {
            browser.confirm();
            changed = true;
        }
        if browser.can_type_path()
            && visible
            && !changed
            && (ui.button("Type path instead (F3)").clicked() || key(ui, Key::F3))
        {
            browser.type_path();
            changed = true;
            *focus_next = true;
        }
    } else if browser.ready() {
        let mut focus = updated | std::mem::take(focus_next);
        if browser.can_toggle()
            && (ui
                .button(if browser.content {
                    "Filter paths (F2)"
                } else {
                    "Search contents (F2)"
                })
                .clicked()
                || key(ui, Key::F2))
        {
            browser.toggle();
            focus = true;
            changed = true;
        }
        for (code, down, page) in [
            (Key::ArrowUp, false, false),
            (Key::ArrowDown, true, false),
            (Key::PageUp, false, true),
            (Key::PageDown, true, true),
        ] {
            if key(ui, code) {
                browser.step(down, page);
                changed = true;
            }
        }
        let label = if !browser.can_toggle() {
            "Relative source path"
        } else if browser.content {
            "Text to find"
        } else {
            "Filter file paths"
        };
        let mut query = browser.query().to_owned();
        ui.label(browser.prompt(false));
        let edit = ui
            .add(
                egui::TextEdit::singleline(&mut query)
                    .id_salt(("project-filter", browser.id, browser.content))
                    .desired_width(f32::INFINITY)
                    .hint_text(label),
            )
            .named(label);
        if focus {
            edit.request_focus();
        }
        if edit.changed() {
            browser.set_query(query);
            changed = true;
        }
        let enter = edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
        if ui
            .button(if browser.needs_search() {
                "Search (Enter)"
            } else {
                "Open (Enter)"
            })
            .clicked()
            || enter
        {
            browser.activate();
            changed = true;
        }
        egui::ScrollArea::vertical()
            .id_salt("project-paths")
            .max_height((ui.ctx().content_rect().height() - 390.0).clamp(70.0, 230.0))
            .show(ui, |ui| {
                for (index, label) in browser.rows() {
                    let selected = index == browser.selected;
                    let prefix = if selected { "> " } else { "" };
                    let row = ui.add(
                        egui::Button::new(format!("{prefix}{label}"))
                            .selected(selected)
                            .wrap(),
                    );
                    if selected && changed {
                        row.scroll_to_me(None);
                    }
                    if row.clicked() {
                        browser.selected = index;
                        browser.activate();
                        changed = true;
                    }
                }
            });
    }
    if !browser.busy() && (ui.button("Refresh preview (F5)").clicked() || key(ui, Key::F5)) {
        browser.refresh();
        changed = true;
    }
    if changed {
        let selected = browser
            .rows()
            .into_iter()
            .find(|(index, _)| *index == browser.selected)
            .map(|(_, label)| label)
            .unwrap_or_default();
        *announcement = Some(format!(
            "{} {} {}",
            browser.header(),
            browser.controls(),
            selected
        ));
        ui.ctx().request_repaint();
    }
    ui.button("Back to chat (Esc)").clicked()
}

pub(super) fn source_rows(
    ui: &mut Ui,
    viewer: &mut Viewer,
    body: &str,
    announcement: &mut Option<String>,
) {
    for (index, line) in body.lines().enumerate() {
        let label = egui::RichText::new(line).monospace();
        if index < 2 {
            ui.add(egui::Label::new(label).wrap());
        } else {
            let row = ui.add(
                egui::Button::new(label)
                    .selected(line.starts_with('>'))
                    .wrap(),
            );
            if row.clicked() {
                viewer.select_row(index - 2, ui.input(|input| input.modifiers.shift));
                *announcement = viewer.body().lines().next().map(str::to_owned);
                ui.ctx().request_repaint();
            }
        }
    }
}
