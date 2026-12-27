//! Whether a finger that came down on a slot moves its value or scrolls the view it stands in. The
//! first points of the drag choose, and until they have, nothing moves.
//!
//! The pointer is followed event by event, so a flick that is over before the next frame is chosen
//! and finished as a slow one is.

use eframe::egui::{Event, Id, PointerButton, Pos2, Response, Ui, style::ScrollAnimation};

/// How far a finger goes before its way is taken for its answer.
const CHOOSES_AT: f32 = 8.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice {
    /// It went along the slot.
    Moves,
    /// It went across the slot, and the view goes with it.
    Scrolls,
}

/// A finger's press on a slot, from where it came down.
#[derive(Clone, Copy)]
struct Press {
    from: Pos2,
    at: Pos2,
    chosen: Option<Choice>,
    /// The last frame its slot was drawn in. One that was not drawn may have missed the lift.
    seen: u64,
}

/// What the pointer on a slot does this frame.
pub(super) struct Heard {
    /// The slot may answer: a mouse is on it, or a finger that has chosen to move it or tapped.
    pub moves: bool,
    /// Where a finger that moves the slot is now, or was as it lifted.
    pub finger_at: Option<Pos2>,
}

/// Hears this slot's pointer. A drag that scrolls has scrolled here.
pub(super) fn heard(ui: &Ui, slot: &Response, level: bool) -> Heard {
    let id: Id = slot.id.with("finger-press");
    let by_a_finger = crate::fingers::point(ui.ctx());
    let frame = ui.ctx().cumulative_frame_nr();
    let mut press = ui
        .data(|data| data.get_temp::<Press>(id))
        .filter(|press| press.seen + 1 >= frame);
    if press.is_none() && !by_a_finger {
        return Heard {
            moves: true,
            finger_at: None,
        };
    }
    let mut finger_at = None;
    // A press that ended this frame had scrolled, and is no click however egui counts it.
    let mut has_scrolled = false;
    let mut scrolled = eframe::egui::Vec2::ZERO;
    let mut follow = |press: &mut Press, to: Pos2| {
        let gone = to - press.from;
        if press.chosen.is_none() && gone.length() >= CHOOSES_AT {
            let along = (gone.x.abs() >= gone.y.abs()) == level;
            press.chosen = Some(if along {
                Choice::Moves
            } else {
                Choice::Scrolls
            });
            // The view catches up with the whole way so far.
            press.at = press.from;
        }
        match press.chosen {
            Some(Choice::Moves) => finger_at = Some(to),
            Some(Choice::Scrolls) => scrolled += to - press.at,
            None => {}
        }
        press.at = to;
    };
    // egui names no widget for a press that is over within the frame it came in.
    let comes_down_here = |at: Pos2| {
        slot.interact_rect.contains(at) && ui.ctx().layer_id_at(at) == Some(slot.layer_id)
    };
    let events = ui.input(|input| input.raw.events.clone());
    for event in &events {
        match *event {
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                ..
            } => {
                press = (by_a_finger && comes_down_here(pos)).then_some(Press {
                    from: pos,
                    at: pos,
                    chosen: None,
                    seen: frame,
                });
            }
            Event::PointerMoved(to) => {
                if let Some(press) = &mut press {
                    follow(press, to);
                }
            }
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                ..
            } => {
                if let Some(mut lifted) = press.take() {
                    follow(&mut lifted, pos);
                    has_scrolled |= lifted.chosen == Some(Choice::Scrolls);
                }
            }
            Event::PointerGone | Event::WindowFocused(false) => press = None,
            _ => {}
        }
    }
    // A lift the window never heard of leaves no press behind.
    let press = press.filter(|_| ui.input(|input| input.pointer.any_down()));
    ui.data_mut(|data| match press {
        Some(press) => {
            data.insert_temp(
                id,
                Press {
                    seen: frame,
                    ..press
                },
            );
        }
        None => data.remove::<Press>(id),
    });
    if scrolled != eframe::egui::Vec2::ZERO {
        ui.scroll_with_delta_animation(scrolled, ScrollAnimation::none());
    }
    Heard {
        moves: finger_at.is_some()
            || (slot.clicked() && !has_scrolled)
            || press.is_some_and(|press| press.chosen == Some(Choice::Moves)),
        finger_at,
    }
}
