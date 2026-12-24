//! Tactile controls with ordinary egui focus and accessibility semantics.
mod knob;
mod list;
mod paint;
mod readout;
mod rocker;

pub use knob::Knob;
pub use list::{ListItems, ShowList};
pub use readout::gain_value;
pub use rocker::switch;

use crate::history::Gesture;
use eframe::egui::{self, Id, Ui};

#[derive(Clone, Default)]
struct FrameState {
    document: u64,
    owner: Option<Id>,
    dragging: Option<PointerDrag>,
}

#[derive(Clone, Copy)]
struct PointerDrag {
    id: Id,
    focus_required: bool,
}

fn state_id() -> Id {
    Id::unique("hardware-control-state")
}

/// Starts a pass with document-scoped owners and no inherited edit notification.
pub fn begin_frame(context: &egui::Context, document: u64) {
    context.data_mut(|data| {
        let state = data.get_temp_mut_or_default::<FrameState>(state_id());
        state.document = document;
        state.owner = None;
        state.dragging = None;
    });
}

/// Names the actual owner independently of row positions and conditional siblings.
pub fn owner<R>(
    ui: &mut Ui,
    owner: impl std::hash::Hash + std::fmt::Debug,
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    let previous = ui.ctx().data_mut(|data| {
        let state = data.get_temp_mut_or_default::<FrameState>(state_id());
        let previous = state.owner;
        state.owner = Some(
            previous
                .unwrap_or(Id::unique(("hardware", state.document)))
                .with(owner),
        );
        previous
    });
    let result = body(ui);
    ui.ctx()
        .data_mut(|data| data.get_temp_mut_or_default::<FrameState>(state_id()).owner = previous);
    result
}

fn parameter_id(ui: &Ui, parameter: impl std::hash::Hash + std::fmt::Debug) -> Id {
    ui.ctx().data_mut(|data| {
        let state = data.get_temp_mut_or_default::<FrameState>(state_id());
        state
            .owner
            .unwrap_or(Id::unique(("hardware", state.document)))
            .with(parameter)
    })
}

/// Only a dial held this pass can continue a project-history gesture.
pub fn project_gesture(context: &egui::Context) -> Option<Gesture> {
    let state = context.data_mut(|data| {
        data.get_temp_mut_or_default::<FrameState>(state_id())
            .clone()
    });
    let drag = state.dragging?;
    let uninterrupted = context.input(|input| {
        !input.events.iter().any(|event| match event {
            egui::Event::Key {
                key, pressed: true, ..
            } => !is_modifier_key(*key),
            egui::Event::AccessKitActionRequest(_) => true,
            _ => false,
        })
    });
    (uninterrupted
        && context.is_being_dragged(drag.id)
        && (!drag.focus_required || context.memory(|memory| memory.has_focus(drag.id))))
    .then(|| Gesture::new(drag.id.value()))
}

pub fn is_modifier_key(key: egui::Key) -> bool {
    matches!(
        key,
        egui::Key::ShiftLeft
            | egui::Key::ShiftRight
            | egui::Key::ControlLeft
            | egui::Key::ControlRight
            | egui::Key::AltLeft
            | egui::Key::AltRight
            | egui::Key::SuperLeft
            | egui::Key::SuperRight
    )
}

/// Marks the control with this id as dragged by the pointer this pass: its edits, from drag
/// start to drag stop, are one history gesture. `focus_required` holds the gesture to the
/// control keeping focus while it is dragged.
pub(crate) fn dragging(ui: &Ui, id: Id, focus_required: bool) {
    ui.ctx().data_mut(|data| {
        let state = data.get_temp_mut_or_default::<FrameState>(state_id());
        state.dragging = Some(PointerDrag { id, focus_required });
    });
}

#[cfg(test)]
pub(crate) mod caller_frames;
#[cfg(test)]
mod tests;
