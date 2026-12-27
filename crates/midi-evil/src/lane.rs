//! One editor for every automation lane, the MIDI lanes and the mixer's alike: the canvas, the
//! pointer's gestures, the point cursor, the commands, the outcomes, the focus ring and the
//! inspector row whose buttons run the same commands as the keys. Each kind of lane supplies an
//! adapter over the events it edits, and nothing outside the adapter indexes the sequence's
//! event lists. Like the roll, the lane is one focusable widget with a cursor, not a node per
//! point; its name carries the cursor's point and its description the key help. Keys reach it
//! through the application's ordered key dispatch, before anything is drawn.

pub mod cursor;
mod drawing;
pub mod edits;
pub mod projection;

use std::ops::RangeInclusive;

use eframe::egui::{self, Rect, Stroke, Vec2, accesskit};

pub use cursor::{LaneContext, LaneCursor, LaneKind};
pub use drawing::{LANE_HEIGHT, Scale};

use self::edits::LaneCommand;
use crate::accessibility::{Accessible, Refusable};
use crate::announcer::Announcer;
use crate::cursor_keeper::Reconciled;
use crate::piano_roll::EditedSequence;
use crate::piano_roll::edits::{Edited, Outcome};
use crate::{speech, theme};

/// One point of a lane: where it is and its value, whatever the event's own type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LanePoint {
    pub tick: u64,
    pub value: f64,
}

/// How a lane's line runs from one point to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// Held until the next point, as a MIDI controller is.
    Stepped,
    /// Ramped to the next point, as the native mixer renders it.
    Linear,
}

/// What a lane editor needs from the events it edits. Positions are within the lane's own
/// points, in tick order, never indexes into the sequence's event list.
pub trait LanePoints {
    /// The lane's points in position order.
    fn points(&self) -> Vec<LanePoint>;
    /// Adds a point; returns its position.
    fn insert(&mut self, tick: u64, value: f64) -> usize;
    /// Moves the point at `position` and sets its value; returns where it now is.
    fn replace(&mut self, position: usize, tick: u64, value: f64) -> usize;
    fn remove(&mut self, position: usize);
    fn range(&self) -> RangeInclusive<f64>;
    /// One Up or Down.
    fn step(&self) -> f64;
    /// One Shift+Up or Shift+Down.
    fn large_step(&self) -> f64;
    /// Values are rounded to whole numbers.
    fn is_whole(&self) -> bool;
    /// What a first point is given.
    fn resting_value(&self) -> f64;
    fn joined_by(&self) -> Join;
    fn value_words(&self, value: f64) -> String;
    /// A value the lane marks with a line of its own, as pitch bend's centre.
    fn centre(&self) -> Option<f64> {
        None
    }
}

/// A value as the lane stores it: inside its range, and whole where the lane's values are.
pub fn fit(value: f64, range: RangeInclusive<f64>, whole: bool) -> f64 {
    let value = value.clamp(*range.start(), *range.end());
    if whole { value.round() } else { value }
}

/// What the lane editor keeps between frames.
#[derive(Debug, Default)]
pub struct LaneEditor {
    pub cursor: LaneCursor,
    /// The lane's canvas, once drawn: the key dispatch addresses it.
    pub widget_id: Option<egui::Id>,
    /// Whether the lane had focus when the last frame ended.
    pub had_focus: bool,
    /// Whether the lane was drawn this frame, read the next: a lane not shown takes no key and
    /// keeps its cursor as it was.
    pub drawn: bool,
    /// A pointer drag that began on a point is moving it.
    dragging: bool,
    /// A field of the inspector changed the cursor's point, and where the point went has not
    /// been said: it is said once, when the field's edit ends.
    field_edit_unsaid: bool,
    scroll_to_cursor: bool,
}

impl LaneEditor {
    /// The person chose another lane or sequence: no cursor, and nothing to say.
    pub fn clear(&mut self) {
        self.cursor.clear();
        self.dragging = false;
        self.field_edit_unsaid = false;
    }

    /// Ends a pointer drag the button still holds, so the pointer's next move edits nothing: undo
    /// and redo call it, or the drag would move the point they had just put back.
    pub fn end_drag(&mut self) {
        self.dragging = false;
    }

    /// Undo or redo gives the cursor back: it is brought into view, as the roll's is.
    pub fn restore(&mut self, context: LaneContext, cursor: Option<usize>, points: &[LanePoint]) {
        self.cursor.set(context, cursor, points);
        self.scroll_to_cursor = self.cursor.index(context).is_some();
    }
}

/// The lane the panel shows, over the sequence the roll's context names.
pub struct ShownLane<'a> {
    pub adapter: Box<dyn LanePoints + 'a>,
    pub context: LaneContext,
    /// "Automation lane" or "Mixer automation lane".
    pub kind: &'static str,
    /// What it automates: "Pitch bend", "CC 1", "Channel pan".
    pub automates: String,
    pub edited: EditedSequence,
    /// How long the canvas is.
    pub timeline_ticks: u64,
}

impl ShownLane<'_> {
    fn describe_point(&self, points: &[LanePoint], position: usize) -> Option<String> {
        let point = points.get(position)?;
        Some(speech::describe_lane_point(
            position,
            points.len(),
            point.tick,
            &self.adapter.value_words(point.value),
            self.edited.meter,
            self.edited.origin,
        ))
    }

    /// The lane's accessible name: what its cursor is on now.
    pub fn name(&self, points: &[LanePoint], editor: &LaneEditor) -> String {
        let point = editor
            .cursor
            .index(self.context)
            .and_then(|position| self.describe_point(points, position));
        speech::lane_name(self.kind, &self.automates, point.as_deref(), points.len())
    }

    /// Where a command left the cursor, said for a button pressed away from the canvas.
    fn where_the_cursor_is(&self, points: &[LanePoint], cursor: Option<usize>) -> String {
        let point = cursor.and_then(|position| self.describe_point(points, position));
        speech::lane_state(point.as_deref(), points.len())
    }

    fn fit(&self, value: f64) -> f64 {
        fit(value, self.adapter.range(), self.adapter.is_whole())
    }

    /// The latest tick a point may have: inside a pattern, or before the end of a `u64`.
    fn last_tick(&self) -> u64 {
        self.edited
            .grid
            .pattern_length
            .unwrap_or(u64::MAX)
            .saturating_sub(1)
    }
}

fn announce(announcer: &mut Announcer, outcome: Outcome, lane: &ShownLane) {
    if let Some(text) = speech::describe_lane_outcome(outcome, lane.edited.origin) {
        announcer.announce(text);
    }
}

/// Finds the cursor's point again after a change the lane did not make, and says so when the
/// cursor had to be cleared.
pub fn reconcile(
    lane: &ShownLane,
    points: &[LanePoint],
    editor: &mut LaneEditor,
    announcer: &mut Announcer,
) {
    if editor.cursor.reconcile(lane.context, points) == Reconciled::Reset {
        announce(announcer, Outcome::SelectionReset, lane);
    }
}

/// Runs one command of the keyboard model on the cursor's point and announces its outcome;
/// returns it with the points as the command left them.
pub fn run_command(
    lane: &mut ShownLane,
    editor: &mut LaneEditor,
    command: LaneCommand,
    announcer: &mut Announcer,
) -> (Edited, Vec<LanePoint>) {
    let points = lane.adapter.points();
    reconcile(lane, &points, editor, announcer);
    let cursor = editor.cursor.index(lane.context);
    let result = edits::apply(
        lane.adapter.as_mut(),
        &points,
        cursor,
        command,
        lane.edited.grid,
    );
    let wrote = matches!(
        result.outcome,
        Outcome::Edited | Outcome::Added | Outcome::Deleted { .. }
    );
    let points = if wrote { lane.adapter.points() } else { points };
    editor.cursor.set(lane.context, result.cursor(), &points);
    // A refusal leaves the view alone; a move or an edit brings the cursor's point into view.
    editor.scroll_to_cursor = result.cursor().is_some() && (result.cursor() != cursor || wrote);
    announce(announcer, result.outcome, lane);
    (result, points)
}

/// Shows the lane's canvas. Returns whether the pointer changed its points.
pub fn show(
    ui: &mut egui::Ui,
    lane: &mut ShownLane,
    editor: &mut LaneEditor,
    announcer: &mut Announcer,
    pixels_per_tick: f32,
    scroll_salt: &str,
) -> bool {
    let mut points = lane.adapter.points();
    reconcile(lane, &points, editor, announcer);
    let scroll_area = egui::ScrollArea::both()
        .id_salt(scroll_salt)
        .auto_shrink([false, false])
        .max_height(LANE_HEIGHT + 16.0)
        .show(ui, |ui| {
            let id = egui::Id::unique(scroll_salt).with("canvas");
            canvas(
                ui,
                id,
                lane,
                editor,
                announcer,
                &mut points,
                pixels_per_tick,
            )
        });
    crate::accessibility::name_scroll_bars(ui.ctx(), scroll_area.id, lane.kind);
    scroll_area.inner
}

/// The canvas, under an id of its own: a place-made one would change with the controls above
/// it, and focus would be lost with it.
fn canvas(
    ui: &mut egui::Ui,
    id: egui::Id,
    lane: &mut ShownLane,
    editor: &mut LaneEditor,
    announcer: &mut Announcer,
    points: &mut Vec<LanePoint>,
    pixels_per_tick: f32,
) -> bool {
    let size = Vec2::new(lane.timeline_ticks as f32 * pixels_per_tick, LANE_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let response = ui.interact(rect, id, egui::Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    // egui gives focus on click only to text fields; without this a pointer selection is
    // something no key can act on.
    if response.clicked_by(egui::PointerButton::Primary) || response.drag_started() {
        response.request_focus();
    }
    editor.widget_id = Some(response.id);
    editor.drawn = true;
    crate::custom_editors::register(ui.ctx(), response.id);
    crate::regions::prefer_stop(ui.ctx(), crate::regions::Region::Automation, response.id);
    if response.has_focus() {
        // Without the filter an arrow key moves focus off the lane; Tab stays egui's.
        let arrows = egui::EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..Default::default()
        };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, arrows));
    } else if editor.had_focus {
        announcer.focus_lost();
    }
    let rect = response.rect;
    let scale = Scale::new(rect, pixels_per_tick, lane.adapter.range());
    let changed = pointer_edits(ui, &response, scale, lane, editor, points);
    if editor.dragging && response.dragged() {
        announcer.drag_in_progress();
    }

    painter.rect_filled(rect, 0.0, theme::BACKGROUND);
    let meter = lane.edited.meter;
    drawing::draw_grid(
        &painter,
        scale,
        lane.timeline_ticks,
        u64::from(meter.ticks_per_quarter.max(1)),
        meter.bar_ticks(),
        lane.adapter.centre(),
    );
    let cursor = editor.cursor.index(lane.context);
    drawing::draw_points(&painter, scale, points, lane.adapter.joined_by(), cursor);
    if std::mem::take(&mut editor.scroll_to_cursor)
        && let Some(point) = cursor.and_then(|position| points.get(position))
    {
        let target = Rect::from_center_size(
            scale.point_position(*point),
            Vec2::splat(2.0 * drawing::HIT_RADIUS),
        );
        ui.scroll_to_rect(target, None);
    }
    if response.has_focus() {
        painter.rect_stroke(
            ui.clip_rect().intersect(rect).shrink(1.0),
            0.0,
            Stroke::new(2.0, theme::IVORY),
            egui::StrokeKind::Inside,
        );
    }
    let name = announcer.focused_name(response.id, lane.name(points, editor));
    // Made before the node is, because the builder holds the context while it runs.
    let description = speech::lane_key_help_on(
        speech::platform_command_key(),
        crate::platform::of(ui.ctx()),
    );
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_role(accesskit::Role::Canvas);
        node.set_label(name);
        node.set_description(description);
    });
    changed
}

/// The pointer's gestures: a click selects a point or adds one, a drag moves one. A drag is one
/// history gesture from its start to its stop, as a dial's is.
fn pointer_edits(
    ui: &egui::Ui,
    response: &egui::Response,
    scale: Scale,
    lane: &mut ShownLane,
    editor: &mut LaneEditor,
    points: &mut Vec<LanePoint>,
) -> bool {
    let snap = lane.edited.grid.snap;
    let last_tick = lane.timeline_ticks.saturating_sub(1).min(lane.last_tick());
    let mut changed = false;
    let cut = crate::layout::press_is_cut(ui.ctx());
    if response.drag_started()
        && !cut
        && let Some(origin) = ui.input(|input| input.pointer.press_origin())
    {
        let hit = scale.point_at(points, origin);
        editor.cursor.set(lane.context, hit, points);
        editor.dragging = hit.is_some();
    }
    if response.dragged() && editor.dragging {
        crate::controls::dragging(ui, response.id, true);
        if let Some(pointer) = response.interact_pointer_pos()
            && let Some(position) = editor.cursor.index(lane.context)
        {
            let before = points[position];
            let pointed_at = scale.tick_at(pointer, snap).min(last_tick);
            // Over a tick another point holds, the point waits where it last was, and goes on
            // once the pointer has passed.
            let tick = if edits::occupied(points, pointed_at, Some(position)) {
                before.tick
            } else {
                pointed_at
            };
            let value = lane.fit(scale.value_at(pointer));
            if before.tick != tick || before.value != value {
                let moved = lane.adapter.replace(position, tick, value);
                *points = lane.adapter.points();
                editor.cursor.set(lane.context, Some(moved), points);
                changed = points[moved] != before;
            }
        }
    }
    if response.drag_stopped() {
        editor.dragging = false;
    }
    if response.clicked_by(egui::PointerButton::Primary)
        && !cut
        && let Some(pointer) = response.interact_pointer_pos()
    {
        match scale.point_at(points, pointer) {
            Some(hit) => editor.cursor.set(lane.context, Some(hit), points),
            None => {
                let tick = scale.tick_at(pointer, snap).min(last_tick);
                // A tick that holds a point already has its value: the click selects that point,
                // for its own handle to be dragged, and adds no second one over it.
                if let Some(held) = points.iter().position(|point| point.tick == tick) {
                    editor.cursor.set(lane.context, Some(held), points);
                    return changed;
                }
                let added = lane.adapter.insert(tick, lane.fit(scale.value_at(pointer)));
                *points = lane.adapter.points();
                editor.cursor.set(lane.context, Some(added), points);
                changed = true;
            }
        }
    }
    changed
}

/// The inspector's buttons: every edit a chord makes, and the two moves that select one of two
/// points that overlap on the canvas, which the nearest-point rule cannot.
const BUTTONS: [(LaneCommand, &str); 6] = [
    (LaneCommand::Previous, "Previous point"),
    (LaneCommand::Next, "Next point"),
    (LaneCommand::Earlier, "Point earlier"),
    (LaneCommand::Later, "Point later"),
    (LaneCommand::Add, "Add point"),
    (LaneCommand::Delete, "Delete point"),
];

fn chord_hint(command: LaneCommand) -> String {
    let (modifier, key) = command.chord();
    format!(
        "{}{} in the lane",
        modifier.prefix(speech::platform_command_key()),
        crate::key_help::key_name(key)
    )
}

/// A field dragged with the pointer is one history gesture from drag start to drag stop.
fn drag_is_one_gesture(ui: &egui::Ui, field: &egui::Response) {
    if field.dragged() {
        crate::controls::dragging(ui, field.id, false);
    }
}

/// The cursor's point, field by field, and a button for every command. A field's edit is the
/// lane's own, so the cursor stays on the point it edits. Returns whether the points changed.
pub fn show_inspector(
    ui: &mut egui::Ui,
    lane: &mut ShownLane,
    editor: &mut LaneEditor,
    announcer: &mut Announcer,
) -> bool {
    let points = lane.adapter.points();
    reconcile(lane, &points, editor, announcer);
    let cursor = editor.cursor.index(lane.context);
    let mut field_edit = None;
    let mut field_in_edit = false;
    let mut pressed = None;
    ui.horizontal_wrapped(|ui| {
        ui.label(&lane.automates);
        for (command, label) in BUTTONS {
            let refused = (command.edits_one_point() && cursor.is_none())
                .then_some(speech::Unavailable::NoPointSelected);
            let button = Refusable::add(ui, refused, egui::Button::new(label))
                .on_hover_text(chord_hint(command));
            if button.clicked() {
                pressed = Some(command);
            }
            if let Some(reason) = button.refusal() {
                announcer.announce(reason);
            }
        }
        // After the buttons: egui's ids follow the order widgets are added in, and fields that
        // appeared before a pressed button would take its id, and with it its focus.
        if let Some(position) = cursor {
            let point = points[position];
            let (mut tick, mut value) = (point.tick, point.value);
            ui.label("Tick");
            let tick_field = ui
                .add(egui::DragValue::new(&mut tick).range(0..=lane.last_tick()))
                .named("Point tick");
            drag_is_one_gesture(ui, &tick_field);
            ui.label("Value");
            let speed = if lane.adapter.is_whole() {
                1.0
            } else {
                lane.adapter.step()
            };
            let value_field = ui
                .add(
                    egui::DragValue::new(&mut value)
                        .range(lane.adapter.range())
                        .speed(speed),
                )
                .named("Point value");
            drag_is_one_gesture(ui, &value_field);
            if tick_field.changed() || value_field.changed() {
                field_edit = Some((position, tick, value));
            }
            field_in_edit = [&tick_field, &value_field]
                .into_iter()
                .any(|field| field.has_focus() || field.dragged());
        } else {
            editor.field_edit_unsaid = false;
            ui.label(egui::RichText::new("No point selected").color(theme::MUTED));
        }
    });
    let mut changed = false;
    if let Some((position, tick, value)) = field_edit {
        let value = lane.fit(value);
        // A tick is read as it is typed, digit by digit, so one that another point holds cannot
        // be refused: the point goes to the free tick nearest after it, or before it at the end.
        let tick = if tick == points[position].tick {
            tick
        } else {
            edits::nearest_free_tick(&points, tick, position, lane.last_tick())
                .unwrap_or(points[position].tick)
        };
        let moved = lane.adapter.replace(position, tick, value);
        let after = lane.adapter.points();
        changed = after != points;
        editor.cursor.set(lane.context, Some(moved), &after);
        editor.field_edit_unsaid |= changed;
    }
    // A field says its own value while it is edited, every keystroke and every frame of a drag;
    // where that left the point is said once, when the edit ends, as a button's command is. A
    // value set from outside — a screen reader's own set-value — is never in an edit, and is said
    // at once.
    if !field_in_edit && std::mem::take(&mut editor.field_edit_unsaid) {
        let after = lane.adapter.points();
        announcer.announce(lane.where_the_cursor_is(&after, editor.cursor.index(lane.context)));
    }
    if let Some(command) = pressed {
        let canvas_focused = editor
            .widget_id
            .is_some_and(|canvas| ui.memory(|memory| memory.has_focus(canvas)));
        let (result, after) = run_command(lane, editor, command, announcer);
        changed |= matches!(
            result.outcome,
            Outcome::Edited | Outcome::Added | Outcome::Deleted { .. }
        );
        // Focused, the canvas's name says where the cursor is; from a button pressed elsewhere
        // nothing would, so the point goes with the outcome.
        if !canvas_focused {
            announcer.announce(lane.where_the_cursor_is(&after, result.cursor()));
        }
    }
    changed
}
