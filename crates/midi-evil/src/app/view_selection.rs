//! The view the editor shows, and the one place it changes. The view is this module's alone, so
//! every route to a view comes through `select_view`, which answers a request for a view the
//! platform does not show by staying where it is: no route anybody adds can arrive at one.

use super::*;
use crate::platform::{self, Shown};

pub(super) struct SelectedView {
    view: View,
    /// The first frame is over, or a view was asked for before it.
    opened: bool,
    /// The context the application draws in, whose platform says which views are shown.
    context: egui::Context,
}

impl SelectedView {
    pub(super) fn new(context: &egui::Context) -> Self {
        Self {
            view: View::default(),
            opened: false,
            context: context.clone(),
        }
    }
}

impl StudioApp {
    pub(super) fn view(&self) -> View {
        self.view.view
    }

    /// The platform the application draws for, as its context records it.
    pub(super) fn platform(&self) -> platform::Platform {
        platform::of(&self.view.context)
    }

    /// The context the application draws in.
    pub(super) fn context(&self) -> &egui::Context {
        &self.view.context
    }

    /// Asks for the next frame at once rather than when the idle repaint comes round.
    pub(super) fn request_frame(&self) {
        self.view.context.request_repaint();
    }

    /// In the first frame, once the layout is picked: a phone opens on the keys, unless a view was
    /// asked for already.
    pub(super) fn open_on_a_view(&mut self) {
        if !self.view.opened && crate::layout::of(&self.view.context).is_phone() {
            self.select_view(View::Keyboard);
        }
        self.view.opened = true;
    }

    /// Shows `view` when this platform shows it, and otherwise stays where it is; says whether
    /// `view` is what is shown now.
    pub(super) fn select_view(&mut self, view: View) -> bool {
        if platform::shows(&self.view.context, Shown::View(view)) {
            self.view.view = view;
            self.view.opened = true;
        }
        self.view.view == view
    }
}
