//! The pointer's gestures on the roll's canvas, through the same edits as the keys: a click
//! selects or draws a note, a drag moves or resizes one, and a drag from empty space selects the
//! notes its rectangle touches.

use eframe::egui::{self, Pos2, Rect, Vec2};
use evil_project::{EventSequence, Note};

use super::{
    EditedSequence, MAX_PITCH, RollState, announce, drawing,
    edits::{self, Outcome, Selection},
};
use crate::announcer::Announcer;

/// How near a note's end, in points, a press resizes it rather than moves it.
const RESIZE_REACH: f32 = 4.0;
/// The same for a finger, which resizes only the cursor's note and never from before its middle.
const FINGER_RESIZE_REACH: f32 = 22.0;
/// How near the edit area's edge, in points, a marquee's pointer scrolls the roll that way.
const EDGE_SCROLL_REACH: f32 = 16.0;
/// How fast it scrolls there, in points a second.
const EDGE_SCROLL_SPEED: f32 = 480.0;
/// The longest a frame counts for in that scroll, in seconds: a stall is not a leap.
const LONGEST_SCROLL_STEP: f32 = 0.1;

/// Where the canvas is: the visible edit area, the whole grid, and its scale.
#[derive(Clone, Copy)]
pub(super) struct Canvas {
    pub edit_area: Rect,
    pub rect: Rect,
    pub pixels_per_tick: f32,
}

/// A rectangle being dragged out from empty space. It holds places and never notes: what it
/// touches is read from the notes as they are, so nothing that changes them under the drag can
/// leave it naming another note.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Marquee {
    /// Where the press was, from the grid's origin, so a scroll under the drag does not move it.
    pressed: Vec2,
    /// Where the press was on the screen, which a scroll leaves alone: which way the pointer is
    /// being dragged now.
    pressed_on_screen: Pos2,
    /// Where the pointer is, from the same origin as `pressed`.
    pointer: Vec2,
    /// Whether the notes it touches join the selection or replace it.
    adding: bool,
}

impl Marquee {
    fn rect(self, canvas: Canvas) -> Rect {
        Rect::from_two_pos(
            canvas.rect.min + self.pressed,
            canvas.rect.min + self.pointer,
        )
    }

    /// The notes whose painted rectangles it touches.
    fn touched(self, notes: &[Note], canvas: Canvas) -> Vec<usize> {
        let rect = self.rect(canvas);
        notes
            .iter()
            .enumerate()
            .filter(|(_, note)| {
                rect.intersects(drawing::note_rect(
                    note,
                    canvas.rect,
                    canvas.pixels_per_tick,
                ))
            })
            .map(|(index, _)| index)
            .collect()
    }

    fn selecting(self, notes: &[Note], selection: &Selection, canvas: Canvas) -> Selection {
        edits::select_touched(notes, selection, &self.touched(notes, canvas), self.adding).selection
    }
}

/// Scrolls the roll towards an edge a marquee's pointer is at or past, for as long as it is held
/// there. The marquee keeps its press from the grid's origin, so it grows by what scrolls in.
/// Only the way it is being dragged: one begun beside an edge does not run off at once.
fn scroll_at_the_edge(ui: &egui::Ui, marquee: Marquee, canvas: Canvas) {
    let reach = canvas.edit_area.shrink(EDGE_SCROLL_REACH);
    let pointer = canvas.rect.min + marquee.pointer;
    let dragged = pointer - marquee.pressed_on_screen;
    // Positive brings in what lies before the edge: earlier ticks, higher pitches.
    let direction = |pointer: f32, dragged: f32, near: f32, far: f32| {
        if pointer < near && dragged < 0.0 {
            1.0
        } else if pointer > far && dragged > 0.0 {
            -1.0
        } else {
            0.0
        }
    };
    let direction = Vec2::new(
        direction(pointer.x, dragged.x, reach.left(), reach.right()),
        direction(pointer.y, dragged.y, reach.top(), reach.bottom()),
    );
    let seconds = ui.input(|input| input.stable_dt).min(LONGEST_SCROLL_STEP);
    // Never past the grid's own edge: egui adds up what is asked for beyond it, and the way back
    // would first have to undo that.
    let before = (canvas.edit_area.min - canvas.rect.min).max(Vec2::ZERO);
    let after = (canvas.rect.max - canvas.edit_area.max).max(Vec2::ZERO);
    let step = (direction * EDGE_SCROLL_SPEED * seconds).clamp(-after, before);
    if step == Vec2::ZERO {
        return;
    }
    ui.scroll_with_delta_animation(step, egui::style::ScrollAnimation::none());
    // A pointer held still sends no events, so the next step is asked for.
    ui.ctx().request_repaint();
}

/// A marquee in progress: its rectangle, and the selection releasing it now would make. The
/// roll paints both; its selection, and so its name, changes once, at the release.
pub(super) fn marquee_preview(
    state: &RollState,
    edited: &EditedSequence,
    notes: &[Note],
    canvas: Canvas,
) -> Option<(Rect, Selection)> {
    let marquee = state.marquee?;
    let held = state.cursor.selection(edited.context);
    Some((marquee.rect(canvas), marquee.selecting(notes, held, canvas)))
}

/// Acts on this frame's pointer gestures.
pub(super) fn edit(
    ui: &egui::Ui,
    response: &egui::Response,
    canvas: Canvas,
    edited: &EditedSequence,
    sequence: &mut dyn EventSequence,
    state: &mut RollState,
    announcer: &mut Announcer,
) {
    let Canvas {
        edit_area,
        rect,
        pixels_per_tick,
    } = canvas;
    let snap = edited.grid.snap;
    // A held Shift or Command, or the toolbar's toggle for a pointer that can hold neither: read
    // when the button goes down, so letting the key go before the button changes nothing.
    if ui.input(|input| input.pointer.primary_pressed()) {
        state.press_adds = state.adding_to_selection
            || ui.input(|input| input.modifiers.shift || input.modifiers.command);
    }
    let adding = state.press_adds;
    let mut result = None;
    let cut = crate::layout::press_is_cut(ui.ctx());
    let finger = crate::fingers::point(ui.ctx());
    let taken = |sequence: &dyn EventSequence, position: Pos2| {
        if finger {
            drawing::note_near(sequence, position, rect, edit_area, pixels_per_tick)
        } else {
            drawing::note_at(sequence, position, rect, pixels_per_tick)
        }
    };
    if response.drag_started()
        && finger
        && !cut
        && let Some(position) = ui.input(|input| input.pointer.press_origin())
        && !edit_area.contains(position)
    {
        // From the keys or the ruler.
        state.end_gestures();
        state.finger_scrolls = true;
    }
    if response.drag_started()
        && !cut
        && let Some(position) = ui.input(|input| input.pointer.press_origin())
        && edit_area.contains(position)
    {
        // A drag whose end never arrived leaves nothing for this one to trip over.
        state.end_gestures();
        let notes = sequence.notes();
        match taken(sequence, position) {
            // A finger has no wheel, and scrolls by what holds no note.
            None if finger && !adding => state.finger_scrolls = true,
            None => {
                let pressed = position - rect.min;
                state.marquee = Some(Marquee {
                    pressed,
                    pressed_on_screen: position,
                    pointer: pressed,
                    adding,
                });
            }
            Some(index) => {
                let held = state.cursor.selection(edited.context);
                let note = drawing::note_rect(&notes[index], rect, pixels_per_tick);
                let from_the_end = (position.x - note.max.x).abs();
                let resizes = if finger {
                    held.cursor() == Some(index)
                        && from_the_end <= FINGER_RESIZE_REACH
                        && position.x > note.center().x
                } else {
                    from_the_end <= RESIZE_REACH
                };
                if resizes {
                    state.resizing_note = Some(index);
                    // A finger may take the end from beside it, and moves it only as far as it goes.
                    // A very short note is drawn longer than it is.
                    let end = notes[index].start_tick + notes[index].duration_ticks;
                    let end = rect.left() + end as f32 * pixels_per_tick;
                    state.grab_offset_points = if finger { position.x - end } else { 0.0 };
                } else {
                    state.dragging_note = Some(index);
                    state.grab_offset_ticks = (drawing::tick_at(position, rect, pixels_per_tick)
                        as i64)
                        .saturating_sub_unsigned(notes[index].start_tick);
                    state.grab_offset_semitones = i16::from(drawing::pitch_at(position, rect))
                        - i16::from(notes[index].pitch);
                }
                let held = state.cursor.selection(edited.context);
                result = Some(edits::grab(notes, held, index, adding));
            }
        }
    }
    if state.finger_scrolls && !cut && (response.dragged() || response.drag_stopped()) {
        let moved = ui.input(|input| {
            // The first frame has the way gone before it was known for a drag.
            match input.pointer.press_origin().zip(input.pointer.latest_pos()) {
                Some((from, to)) if response.drag_started() => to - from,
                _ => input.pointer.delta(),
            }
        });
        ui.scroll_with_delta_animation(moved, egui::style::ScrollAnimation::none());
    }
    // The rectangle takes the pointer's last place from the frame the button comes up in.
    if !cut
        && (response.dragged() || response.drag_stopped())
        && let Some(marquee) = &mut state.marquee
        && let Some(position) = response.interact_pointer_pos()
    {
        marquee.pointer = position - rect.min;
        if response.dragged() {
            scroll_at_the_edge(ui, *marquee, canvas);
        }
    }
    if response.dragged()
        && let Some(position) = response.interact_pointer_pos()
    {
        // The grab of this frame, when the drag began in it, is the selection that changes.
        let held = match &result {
            Some(grabbed) => grabbed.selection.clone(),
            None => state.cursor.selection(edited.context).clone(),
        };
        if let Some(index) = state.dragging_note {
            let pitch = i16::from(drawing::pitch_at(position, rect)) - state.grab_offset_semitones;
            let pitch = pitch.clamp(0, i16::from(MAX_PITCH)) as u8;
            let start_tick = drawing::snap_tick(
                drawing::tick_at(position, rect, pixels_per_tick)
                    .saturating_add_signed(-state.grab_offset_ticks),
                snap,
            );
            result = Some(edits::move_selection_to(
                sequence.notes_mut(),
                &held,
                index,
                pitch,
                start_tick,
                edited.grid,
            ));
        } else if let Some(index) = state.resizing_note {
            let (_, tick) = drawing::position_to_note(
                position - egui::vec2(state.grab_offset_points, 0.0),
                rect,
                pixels_per_tick,
                snap,
            );
            result = Some(edits::resize_selection_to(
                sequence.notes_mut(),
                &held,
                index,
                tick,
                edited.grid,
            ));
        }
    }
    if response.drag_stopped() {
        state.dragging_note = None;
        state.resizing_note = None;
        state.finger_scrolls = false;
        if let Some(marquee) = state.marquee.take() {
            // Joined to the selection as it is now, not as it was when the drag began.
            let notes = sequence.notes();
            let held = state.cursor.selection(edited.context);
            result = Some(edits::Edited {
                selection: marquee.selecting(notes, held, canvas),
                outcome: Outcome::Moved,
            });
        }
    }
    if response.clicked_by(egui::PointerButton::Primary)
        && !cut
        && let Some(position) = response.interact_pointer_pos()
        && edit_area.contains(position)
    {
        let held = state.cursor.selection(edited.context);
        result = match taken(sequence, position) {
            Some(index) if adding => Some(edits::toggle(sequence.notes(), held, index)),
            Some(index) => Some(edits::select(sequence.notes(), Some(index))),
            // Someone adding to a selection is selecting: a stray note is the worse surprise,
            // and a click that does nothing says why.
            None if adding => Some(edits::Edited {
                selection: held.clone(),
                outcome: Outcome::NoNoteDrawn,
            }),
            None => {
                let (pitch, start_tick) =
                    drawing::position_to_note(position, rect, pixels_per_tick, snap);
                Some(edits::add_at(
                    sequence.notes_mut(),
                    pitch,
                    start_tick,
                    edited.grid,
                ))
            }
        };
    }
    if let Some(result) = result {
        state
            .cursor
            .set_selection(edited.context, result.selection, sequence.notes());
        if matches!(result.outcome, Outcome::NoRoom | Outcome::NoNoteDrawn) {
            announce(announcer, result.outcome, edited.origin);
        }
    }
}

#[cfg(test)]
mod tests;
