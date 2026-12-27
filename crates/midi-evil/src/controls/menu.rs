//! A menu whose items are pressed again and again, or are fields and switches: it stays open until
//! something outside it is pressed.

use eframe::egui::{
    self, PopupCloseBehavior, Response, Ui,
    containers::menu::{MenuButton, MenuConfig},
};

/// Shows the menu's button with these words, and the menu named for them.
pub fn menu_that_stays(ui: &mut Ui, caption: &str, items: impl FnOnce(&mut Ui)) -> Response {
    let button = crate::layout::short_button(ui.ctx(), caption);
    let stays = MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside);
    let name = format!("{caption} menu");
    let (response, _) =
        MenuButton::from_button(button)
            .config(stays)
            .ui(ui, |ui: &mut egui::Ui| {
                // A menu's own style takes the box from a button and from a field.
                ui.reset_style();
                crate::layout::menu_body(ui, &name, items);
            });
    crate::accessibility::name_menu(ui.ctx(), &response, &name);
    response
}

/// Shows this button, and the menu of this name: each of its commands closes it, and nothing else
/// in it does. egui's own closes at any press, so at one on the bar that scrolls it.
pub fn menu_of_commands(
    ui: &mut Ui,
    button: egui::Button<'_>,
    name: &str,
    items: impl FnOnce(&mut Ui),
) -> Response {
    let closes = MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside);
    let (response, _) = MenuButton::from_button(button)
        .config(closes)
        .ui(ui, |ui| crate::layout::menu_body(ui, name, items));
    crate::accessibility::name_menu(ui.ctx(), &response, name);
    response
}

/// After everything is drawn: an Escape that closed the menu the focus was in leaves it on the
/// button that opened the menu. egui leaves it nowhere.
pub fn escape_from_a_menu_goes_to_its_button(context: &egui::Context) {
    let memory = egui::Id::unique("menu-with-the-focus");
    let opener: Option<egui::Id> = context.data(|data| data.get_temp(memory)).flatten();
    let focused = context.memory(|memory| memory.focused());
    if let Some(opener) = opener
        && focused.is_none()
        && context.input(|input| input.key_pressed(egui::Key::Escape))
        && context.viewport(|viewport| viewport.this_pass.widgets.get(opener).is_some())
    {
        context.memory_mut(|memory| memory.request_focus(opener));
        context.request_repaint();
    }
    let opener = focused.and_then(|on| crate::layout::opener_of_the_menu_with(context, on));
    context.data_mut(|data| data.insert_temp(memory, opener));
}
