//! Tactile controls with ordinary egui focus and accessibility semantics.
mod finger_choice;
mod knob;
mod list;
mod menu;
mod paint;
mod parameter;
mod readout;
mod rocker;
mod unavailable;

pub use knob::{Fader, Knob, Rail, Wheel, WheelPointer};
pub use list::{ListItems, ShowList};
pub use menu::{escape_from_a_menu_goes_to_its_button, menu_of_commands, menu_that_stays};
pub use parameter::{PARAMETER_KEYS, ParameterKey, Unit, parameter_key};
pub use rocker::switch;
pub use unavailable::{
    command, describe, field, readable, refuse, refuse_a_change, take_refusal, unavailable_while,
    why_unavailable,
};

use crate::history::Gesture;
use crate::speech::Unavailable;
use eframe::egui::{self, Id, Ui};

#[derive(Clone, Default)]
struct FrameState {
    document: u64,
    owner: Option<Id>,
    dragging: Option<PointerDrag>,
    held: Option<HeldKey>,
    /// Why the controls being drawn change nothing now.
    unavailable: Option<Unavailable>,
    /// Why a control did nothing, since the last time it was asked for.
    refused: Option<Unavailable>,
    /// The control a pointer still down was last refused by.
    refused_under_the_pointer: Option<Id>,
}

/// A parameter whose key is held down this pass, and that key.
#[derive(Clone, Copy)]
struct HeldKey {
    id: Id,
    key: egui::Key,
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
    let pointer_down =
        context.input(|input| input.pointer.any_down() || input.pointer.any_released());
    context.data_mut(|data| {
        let state = data.get_temp_mut_or_default::<FrameState>(state_id());
        state.document = document;
        state.owner = None;
        state.dragging = None;
        state.held = None;
        state.unavailable = None;
        if !pointer_down {
            state.refused_under_the_pointer = None;
        }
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

/// Draws under an id of its owner's own, which nothing drawn before it shifts.
fn owned_place<R>(
    ui: &mut Ui,
    place: impl std::hash::Hash + std::fmt::Debug,
    contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    let id = parameter_id(ui, place);
    ui.scope_builder(egui::UiBuilder::new().scope_id(id), contents)
        .inner
}

/// Only a parameter dragged or held by its key this pass can continue a project-history
/// gesture. Any other key pressed, or any accessibility action, ends it: those are edits of
/// their own. The held key's own press and repeats are the gesture.
pub fn project_gesture(context: &egui::Context) -> Option<Gesture> {
    let state = context.data_mut(|data| {
        data.get_temp_mut_or_default::<FrameState>(state_id())
            .clone()
    });
    let interrupted_by = |held_key: Option<egui::Key>| {
        context.input(|input| {
            input.events.iter().any(|event| match event {
                egui::Event::Key {
                    key, pressed: true, ..
                } => !is_modifier_key(*key) && Some(*key) != held_key,
                egui::Event::AccessKitActionRequest(_) => true,
                _ => false,
            })
        })
    };
    if let Some(drag) = state.dragging {
        // A press that egui cannot yet tell from a click is the start of the same gesture, and
        // the release of one that was a click after all is its end.
        let pressed = || {
            context
                .read_response(drag.id)
                .is_some_and(|response| response.is_pointer_button_down_on() || response.clicked())
        };
        return (!interrupted_by(None)
            && (context.is_being_dragged(drag.id)
                || context.drag_stopped_id() == Some(drag.id)
                || pressed())
            && (!drag.focus_required || context.memory(|memory| memory.has_focus(drag.id))))
        .then(|| Gesture::new(drag.id.value()));
    }
    let held = state.held?;
    (!interrupted_by(Some(held.key)) && context.memory(|memory| memory.has_focus(held.id)))
        .then(|| Gesture::new(held.id.value()))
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

/// Marks the focused parameter with this id as held by `key` this pass.
fn holding(ui: &Ui, id: Id, key: egui::Key) {
    ui.ctx().data_mut(|data| {
        let state = data.get_temp_mut_or_default::<FrameState>(state_id());
        state.held = Some(HeldKey { id, key });
    });
}

#[cfg(test)]
pub(crate) mod caller_frames;
#[cfg(test)]
mod tests;
