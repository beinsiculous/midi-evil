//! A combo box's list, closed the same way whatever chooses from it. egui closes the list on a
//! pointer's click and on Escape, and on nothing else: a choice made with keys or by an assistive
//! technology's press leaves it open, and every key after it waits behind the list; Escape leaves
//! nothing focused. So every list keeps one rule:
//!
//! - any choice closes it: a pointer's, a key's or an assistive technology's;
//! - closed by anything but a pointer's click — a choice made with keys or by a press, or Escape —
//!   it gives the focus back to the combo box that opened it. A pointer's choice is left as egui
//!   leaves it.
//!
//! Neither does egui name a combo box: a label drawn beside one is tied to nothing, and a screen
//! reader says "combo box" and its value alone. So the list is not shown without a name for the
//! combo box — the words of its visible label, where it has one — and one for the list it opens.
//!
//! A combo box is shown with [`ShowList::show_list`] and its items are [`ListItems::list_value`]
//! and [`ListItems::list_label`]. The crate's `clippy.toml` refuses egui's own `show_ui`,
//! `show_index`, `selectable_value` and `selectable_label`, so no list is drawn without the rule.

use eframe::egui::{self, InnerResponse, IntoAtoms, Response, Ui, UiKind};

use crate::accessibility::{Accessible, name_menu};

pub trait ShowList {
    /// Shows the combo box with the accessible name `name` and `items` in its list, whose name is
    /// `list_name`, and gives the focus back to the combo box when its list closes this frame
    /// other than by a pointer's click.
    fn show_list<R>(
        self,
        ui: &mut Ui,
        name: &str,
        list_name: &str,
        items: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>>;
}

impl ShowList for egui::ComboBox<'_> {
    fn show_list<R>(
        self,
        ui: &mut Ui,
        name: &str,
        list_name: &str,
        items: impl FnOnce(&mut Ui) -> R,
    ) -> InnerResponse<Option<R>> {
        #[expect(
            clippy::disallowed_methods,
            reason = "the one place a combo box's list is shown"
        )]
        let mut shown = self.show_ui(ui, items);
        shown.response = shown.response.named(name);
        if let Some(reason) = super::why_unavailable(ui.ctx()) {
            super::describe(ui.ctx(), shown.response.id, reason);
        }
        name_menu(ui.ctx(), &shown.response, list_name);
        // egui gives the list's contents back only when the list was open as it was drawn.
        let was_open = shown.inner.is_some();
        let closed = was_open && !egui::ComboBox::is_open(ui.ctx(), shown.response.id);
        if closed && !ui.input(|input| input.pointer.any_click()) {
            shown.response.request_focus();
        }
        shown
    }
}

pub trait ListItems {
    /// `selectable_value` for an item of a combo box's list: chosen by any means, it closes the
    /// list.
    fn list_value<'a, Value: PartialEq>(
        &mut self,
        current: &mut Value,
        value: Value,
        text: impl IntoAtoms<'a>,
    ) -> Response;

    /// `selectable_label` for an item of a combo box's list: chosen by any means, it closes the
    /// list.
    fn list_label<'a>(&mut self, selected: bool, text: impl IntoAtoms<'a>) -> Response;
}

impl ListItems for Ui {
    fn list_value<'a, Value: PartialEq>(
        &mut self,
        current: &mut Value,
        value: Value,
        text: impl IntoAtoms<'a>,
    ) -> Response {
        // An unavailable list can still be opened and read; its items choose nothing.
        if let Some(reason) = super::why_unavailable(self.ctx()) {
            let item = self.list_label(*current == value, text);
            super::describe(self.ctx(), item.id, reason);
            if item.clicked() && *current != value {
                super::refuse(self.ctx(), reason);
            }
            return item;
        }
        #[expect(clippy::disallowed_methods, reason = "the list's own item")]
        let item = self.selectable_value(current, value, text);
        close_when_chosen(self, &item);
        item
    }

    fn list_label<'a>(&mut self, selected: bool, text: impl IntoAtoms<'a>) -> Response {
        #[expect(clippy::disallowed_methods, reason = "the list's own item")]
        let item = self.selectable_label(selected, text);
        close_when_chosen(self, &item);
        item
    }
}

fn close_when_chosen(ui: &Ui, item: &Response) {
    if item.clicked() {
        // A combo box's list is a menu of its own, so this closes the list and never the window
        // or the menu the combo box is in.
        ui.close_kind(UiKind::Menu);
    }
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
