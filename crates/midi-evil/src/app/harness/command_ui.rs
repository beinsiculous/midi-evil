use super::{Panel, library::Library, operations::LABELS};
use eframe::egui::{self, Key, Modifiers, Ui};

impl Panel {
    pub(super) fn choose_command(
        &mut self,
        ui: &mut Ui,
        announcement: &mut Option<String>,
    ) -> bool {
        let Some(Library::Tests(tests)) = &mut self.chat.library else {
            return false;
        };
        let selection = &mut tests.operation;
        if !selection.choosing {
            return false;
        }
        ui.heading("Development commands");
        ui.label("Up/Down to select. Enter previews the operation.");
        let previous = selection.choice;
        for (key, forward) in [(Key::ArrowDown, true), (Key::ArrowUp, false)] {
            if ui.input_mut(|input| input.consume_key(Modifiers::NONE, key)) {
                selection.choose(forward);
            }
        }
        for (index, label) in LABELS.iter().enumerate() {
            if ui.radio(index == selection.choice, *label).clicked() {
                selection.choice = index;
            }
        }
        let mut submit = false;
        if selection.choice == 1 {
            let response = ui.add(
                egui::TextEdit::singleline(&mut selection.filter)
                    .char_limit(97)
                    .hint_text("Test name substring"),
            );
            let focus = response.id.with("focus-next");
            if ui
                .data_mut(|data| data.remove_temp::<bool>(focus))
                .is_some()
            {
                response.request_focus();
            }
            if previous != selection.choice {
                ui.data_mut(|data| data.insert_temp(focus, true));
                ui.ctx().request_repaint();
            }
            submit = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            if selection.filter.len() > 96 {
                ui.label("Too long. Shorten the filter to 96 bytes.");
            } else if !selection.valid() {
                ui.label("Enter a test name such as module::test_name.");
            }
            ui.label(format!(
                "{}/96 bytes · letters, digits, _ and ::",
                selection.filter.len()
            ));
        }
        if previous != selection.choice {
            *announcement = Some(LABELS[selection.choice].to_owned());
        }
        let enter = ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Enter));
        if ui
            .add_enabled(selection.valid(), egui::Button::new("Preview (Enter)"))
            .clicked()
            || submit
            || enter
        {
            tests.choose_operation(&self.chat.retained, &self.chat.verification);
            *announcement = Some(tests.instructions());
        } else if ui.button("Back to preview (Esc)").clicked()
            || ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
        {
            selection.menu_cancel();
            *announcement = Some(tests.instructions());
        }
        true
    }
}

pub(super) fn command_controls(
    ui: &mut Ui,
    tests: &super::test_runner::Tests,
    visible: bool,
    opened: bool,
    mut action: Option<usize>,
) -> Option<usize> {
    if tests.busy() {
        if ui.button("Cancel operation (F1)").clicked()
            || ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F1))
        {
            action = Some(1);
        }
    } else if tests.confirming() {
        if !visible {
            ui.label("Enlarge window to confirm.");
        }
        if ui.button("Commands (F2)").clicked()
            || ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::F2))
        {
            action = Some(2);
        }
        let title = if tests.has_next_page() {
            "Next page (F6)"
        } else {
            "Run operation (F6)"
        };
        let clicked = ui.add_enabled(visible, egui::Button::new(title)).clicked();
        let pressed=ui.input(|input|input.events.iter().any(|event|{
 matches!(event,egui::Event::Key{key:Key::F6,pressed:true,repeat:false,modifiers,..} if modifiers.is_none())
 }));
        if tests.summary.is_some() {
            ui.horizontal_wrapped(|ui| {
                for (label, key, number) in [
                    ("Reopen (F3)", Key::F3, 3),
                    ("Clear results (F4)", Key::F4, 4),
                ] {
                    let clicked = ui.button(label).clicked();
                    if !opened
                        && (clicked
                            || ui.input_mut(|input| input.consume_key(Modifiers::NONE, key)))
                    {
                        action = Some(number);
                    }
                }
            });
        }
        if visible && !opened && action.is_none() && (clicked || pressed) {
            action = Some(6);
        }
    }
    action
}
