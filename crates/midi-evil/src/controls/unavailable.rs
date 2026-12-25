//! A control that is unavailable and still a Tab stop: it can be read, is described by the reason,
//! and changes nothing when it is moved, chosen, typed in or pressed but to have the reason said.
//! One that left the walk would take the focus with it, and a page of them would leave nothing to
//! read.

use super::{FrameState, owned_place, state_id};
use crate::accessibility::{Accessible, Refusable};
use crate::speech::{self, Unavailable};
use eframe::egui::{self, Response, Ui};

/// Draws `body` with every control of this module in it unavailable, where a reason is given. A
/// reason around it comes first: what would make one control available is nothing while all of
/// them are not.
pub fn unavailable_while<R>(
    ui: &mut Ui,
    reason: Option<Unavailable>,
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    let swap = |context: &egui::Context, reason: Option<Unavailable>| {
        context.data_mut(|data| {
            std::mem::replace(
                &mut data
                    .get_temp_mut_or_default::<FrameState>(state_id())
                    .unavailable,
                reason,
            )
        })
    };
    let around = why_unavailable(ui.ctx());
    swap(ui.ctx(), around.or(reason));
    let drawn = body(ui);
    swap(ui.ctx(), around);
    drawn
}

/// Why the control about to be drawn is unavailable, if it is.
pub fn why_unavailable(context: &egui::Context) -> Option<Unavailable> {
    context.data_mut(|data| {
        data.get_temp_mut_or_default::<FrameState>(state_id())
            .unavailable
    })
}

/// A control was asked to change and did not.
pub fn refuse(context: &egui::Context, reason: Unavailable) {
    context.data_mut(|data| {
        data.get_temp_mut_or_default::<FrameState>(state_id())
            .refused = Some(reason);
    });
}

/// The same for a value that would have moved: a pointer's drag asks in every frame of it, and is
/// refused once.
pub fn refuse_a_change(context: &egui::Context, control: egui::Id, reason: Unavailable) {
    let with_a_pointer =
        context.input(|input| input.pointer.any_down() || input.pointer.any_released());
    let asked_before = context.data_mut(|data| {
        let state = data.get_temp_mut_or_default::<FrameState>(state_id());
        let before = state.refused_under_the_pointer == Some(control);
        state.refused_under_the_pointer = with_a_pointer.then_some(control);
        with_a_pointer && before
    });
    if !asked_before {
        refuse(context, reason);
    }
}

/// Why a control did nothing since this was last asked, for its caller to say.
pub fn take_refusal(context: &egui::Context) -> Option<&'static str> {
    context
        .data_mut(|data| {
            data.get_temp_mut_or_default::<FrameState>(state_id())
                .refused
                .take()
        })
        .map(speech::unavailable_reason)
}

/// Tells assistive technology that the control is unavailable, and why.
pub fn describe(context: &egui::Context, control: egui::Id, reason: Unavailable) {
    context.accesskit_node_builder(control, |node| {
        node.set_disabled();
        node.set_description(speech::unavailable_reason(reason));
    });
}

/// A button that stays a Tab stop while it is `refused`, on every platform, known by `id` within
/// its owner, so that nothing drawn before it takes the focus from it. Says whether it was pressed
/// while it was available.
pub fn command(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    refused: Option<Unavailable>,
    button: egui::Button<'_>,
    name: &str,
) -> (Response, bool) {
    let refused = why_unavailable(ui.ctx()).or(refused);
    let button = owned_place(ui, id, |ui| {
        Refusable::add_reachable(ui, refused, button).named(name)
    });
    if let Some(reason) = refused
        && button.refusal().is_some()
    {
        refuse(ui.ctx(), reason);
    }
    let pressed = button.clicked();
    (button.response, pressed)
}

/// A button that only reads: it changes nothing, so it answers while the controls around it do not.
pub fn readable(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    button: egui::Button<'_>,
    name: &str,
) -> (Response, bool) {
    let button = owned_place(ui, id, |ui| ui.add(button)).named(name);
    let pressed = button.clicked();
    (button, pressed)
}

/// A line of text typed in, named `name`; says whether it changed.
pub fn field(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    text: &mut String,
    name: &str,
    width: f32,
) -> bool {
    let id = super::parameter_id(ui, id);
    let unavailable = why_unavailable(ui.ctx());
    let mut typed = text.clone();
    let response = ui
        .add(
            egui::TextEdit::singleline(&mut typed)
                .id(id)
                .desired_width(width),
        )
        .named(name);
    if let Some(reason) = unavailable {
        describe(ui.ctx(), response.id, reason);
        if response.changed() {
            refuse(ui.ctx(), reason);
        }
        return false;
    }
    if response.changed() {
        *text = typed;
    }
    response.changed()
}
