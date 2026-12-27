use eframe::egui::{self, Modifiers, Pos2, Rect, Vec2};
use evil_project::{Note, Project, Track};

use super::super::{
    EditedSequence, RollState,
    drawing::{self, KEY_HEIGHT, KEYBOARD_WIDTH, RULER_HEIGHT},
    edits::{RollCommand, Selection},
    run_command, sequence_context, show,
};
use crate::{announcer::Announcer, theme};

fn note_at(pitch: u8, start_tick: u64, duration_ticks: u64) -> Note {
    Note {
        pitch,
        velocity: 100,
        start_tick,
        duration_ticks,
    }
}

/// Three notes two beats apart, each two semitones above the last, half a beat long.
fn three_notes() -> Vec<Note> {
    vec![
        note_at(60, 480, 240),
        note_at(62, 1_440, 240),
        note_at(64, 2_400, 240),
    ]
}

/// The roll of one track, driven by pointer events as a window would send them.
struct Roll {
    context: egui::Context,
    project: Project,
    state: RollState,
    announcer: Announcer,
    time: f64,
    width: f32,
    /// What stands over the roll.
    above: f32,
}

impl Roll {
    fn new(notes: Vec<Note>) -> Self {
        let context = egui::Context::default();
        theme::install(&context);
        let mut project = Project::new("Pointer");
        project.add_track(Track::default()).unwrap();
        project.tracks[0].notes = notes;
        let mut roll = Self {
            context,
            project,
            state: RollState::default(),
            announcer: Announcer::default(),
            time: 0.0,
            width: 900.0,
            above: 0.0,
        };
        roll.frame(vec![], Modifiers::NONE);
        roll.frame(vec![], Modifiers::NONE);
        roll
    }

    fn frame(&mut self, mut events: Vec<egui::Event>, modifiers: Modifiers) {
        self.time += 0.1;
        events.insert(0, egui::Event::ModifiersChanged(modifiers));
        let Self {
            context,
            project,
            state,
            announcer,
            time,
            width,
            above,
        } = self;
        let _ = crate::headless_frame::run(
            context,
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(*width, 600.0))),
                time: Some(*time),
                events,
                ..Default::default()
            },
            |ui| {
                crate::fingers::begin_frame(ui.ctx());
                crate::layout::begin_frame(ui);
                ui.add_space(*above);
                let edited = EditedSequence::new(project, sequence_context(project, state, 0));
                show(
                    ui,
                    &edited,
                    &mut project.tracks[0],
                    state,
                    Default::default(),
                    announcer,
                );
            },
        );
    }

    fn press(&mut self, position: Pos2, modifiers: Modifiers) {
        self.frame(
            vec![
                egui::Event::PointerMoved(position),
                button(position, true, modifiers),
            ],
            modifiers,
        );
    }

    fn release(&mut self, position: Pos2, modifiers: Modifiers) {
        self.frame(vec![button(position, false, modifiers)], modifiers);
    }

    fn click(&mut self, position: Pos2, modifiers: Modifiers) {
        self.press(position, modifiers);
        self.release(position, modifiers);
    }

    /// Presses, and moves the pointer to the far end in two steps without letting go.
    fn drag_to(&mut self, from: Pos2, to: Pos2, modifiers: Modifiers) {
        self.press(from, modifiers);
        for position in [from + (to - from) * 0.5, to] {
            self.frame(vec![egui::Event::PointerMoved(position)], modifiers);
        }
    }

    fn drag(&mut self, from: Pos2, to: Pos2, modifiers: Modifiers) {
        self.drag_to(from, to, modifiers);
        self.release(to, modifiers);
    }

    fn notes(&self) -> &[Note] {
        &self.project.tracks[0].notes
    }

    fn selection(&self) -> Selection {
        let context = sequence_context(&self.project, &self.state, 0);
        self.state.cursor.selection(context).clone()
    }

    fn selected(&self) -> Vec<usize> {
        self.selection().notes().to_vec()
    }

    fn select(&mut self, selection: Selection) {
        let context = sequence_context(&self.project, &self.state, 0);
        self.state
            .cursor
            .set_selection(context, selection, &self.project.tracks[0].notes);
        self.frame(vec![], Modifiers::NONE);
    }

    /// Where a note is painted.
    fn rect_of(&self, index: usize) -> Rect {
        let board = self
            .context
            .read_response(self.state.widget_id.unwrap())
            .unwrap()
            .rect;
        let grid = Rect::from_min_max(
            board.min + Vec2::new(KEYBOARD_WIDTH, RULER_HEIGHT),
            board.max,
        );
        drawing::note_rect(
            &self.notes()[index],
            grid,
            self.state.pixels_per_tick(self.project.ticks_per_quarter),
        )
    }

    /// The corners of a rectangle around the notes from one to another: empty space below and
    /// before the first, and above and after the last.
    fn around(&self, first: usize, last: usize) -> (Pos2, Pos2) {
        let (first, last) = (self.rect_of(first), self.rect_of(last));
        (
            first.left_bottom() + Vec2::new(-10.0, 6.0),
            last.right_top() + Vec2::new(10.0, -6.0),
        )
    }

    fn delete(&mut self) {
        let Self {
            project,
            state,
            announcer,
            ..
        } = self;
        let edited = EditedSequence::new(project, sequence_context(project, state, 0));
        run_command(
            &mut project.tracks[0],
            state,
            &edited,
            RollCommand::Delete,
            announcer,
        );
    }
}

fn button(position: Pos2, pressed: bool, modifiers: Modifiers) -> egui::Event {
    egui::Event::PointerButton {
        pos: position,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    }
}

#[test]
fn a_drag_from_empty_space_selects_the_notes_it_touches_once_it_is_let_go() {
    let mut roll = Roll::new(three_notes());
    roll.select(Selection::one(2));
    let (from, to) = roll.around(0, 1);
    roll.drag_to(from, to, Modifiers::NONE);
    assert_eq!(
        roll.selected(),
        [2],
        "the selection is the one it was until the pointer lets go"
    );
    assert!(roll.state.marquee.is_some());
    roll.release(to, Modifiers::NONE);
    assert_eq!(roll.selected(), [0, 1]);
    assert_eq!(
        roll.selection().cursor(),
        Some(0),
        "the first of them in walk order"
    );
    assert_eq!(roll.state.marquee, None);
    assert_eq!(roll.notes(), three_notes(), "selecting draws no note");
}

#[test]
fn a_window_that_changes_size_under_a_drag_selects_what_the_drag_had_touched() {
    let mut roll = Roll::new(three_notes());
    let (from, to) = roll.around(0, 0);
    let before = roll.rect_of(0).top();
    roll.drag_to(from, to, Modifiers::NONE);
    roll.width = 420.0;
    roll.above = 30.0;
    roll.frame(vec![], Modifiers::NONE);
    roll.frame(vec![], Modifiers::NONE);
    assert_ne!(roll.rect_of(0).top(), before, "the grid moved");
    assert_eq!(roll.selected(), vec![0]);
    roll.release(to, Modifiers::NONE);
    assert_eq!(roll.selected(), vec![0]);
}

#[test]
fn a_drag_that_begins_as_the_window_changes_size_takes_hold_of_nothing() {
    let mut roll = Roll::new(three_notes());
    roll.click(roll.rect_of(1).center(), Modifiers::NONE);
    let (notes, selected) = (roll.notes().to_vec(), roll.selected());
    let at = roll.rect_of(0).center();
    roll.press(at, Modifiers::NONE);
    roll.width = 420.0;
    let moved = at + Vec2::new(0.0, 30.0);
    roll.frame(vec![egui::Event::PointerMoved(moved)], Modifiers::NONE);
    roll.release(moved, Modifiers::NONE);
    assert_eq!(roll.notes(), notes);
    assert_eq!(roll.selected(), selected);
}

#[test]
fn a_drag_over_nothing_clears_the_selection() {
    let mut roll = Roll::new(three_notes());
    roll.select(Selection::of(0, [0, 1]));
    let below = roll.rect_of(0).left_bottom() + Vec2::new(-10.0, 30.0);
    roll.drag(below, below + Vec2::new(60.0, 20.0), Modifiers::NONE);
    assert_eq!(roll.selected(), [0usize; 0]);
    assert_eq!(roll.notes(), three_notes());
}

#[test]
fn a_drag_with_shift_or_command_adds_what_it_touches_and_keeps_the_cursor() {
    for modifiers in [Modifiers::SHIFT, Modifiers::COMMAND] {
        let mut roll = Roll::new(three_notes());
        roll.select(Selection::one(2));
        let (from, to) = roll.around(0, 0);
        roll.drag(from, to, modifiers);
        assert_eq!(roll.selected(), [0, 2]);
        assert_eq!(roll.selection().cursor(), Some(2));
    }
}

#[test]
fn a_note_deleted_under_an_adding_drag_leaves_nothing_stale_selected() {
    let mut roll = Roll::new(three_notes());
    roll.select(Selection::one(0));
    let (from, to) = roll.around(1, 2);
    roll.drag_to(from, to, Modifiers::SHIFT);
    roll.delete();
    assert_eq!(roll.notes(), &three_notes()[1..]);
    // The rectangle was drawn around the two notes that are left, wherever they are listed.
    roll.release(to, Modifiers::SHIFT);
    assert_eq!(roll.selected(), [0, 1]);
}

#[test]
fn a_click_with_a_modifier_takes_a_note_in_or_out_and_draws_nothing() {
    let mut roll = Roll::new(three_notes());
    roll.select(Selection::one(0));
    roll.click(roll.rect_of(2).center(), Modifiers::SHIFT);
    assert_eq!(roll.selected(), [0, 2]);
    assert_eq!(roll.selection().cursor(), Some(2), "on the note just added");
    roll.click(roll.rect_of(2).center(), Modifiers::COMMAND);
    assert_eq!(roll.selected(), [0]);
    assert_eq!(
        roll.selection().cursor(),
        Some(0),
        "taken out from under the cursor, which goes to the first note left"
    );
    let empty = roll.rect_of(0).center() + Vec2::new(0.0, 3.0 * KEY_HEIGHT);
    roll.click(empty, Modifiers::SHIFT);
    assert_eq!(
        roll.notes(),
        three_notes(),
        "someone selecting draws no note"
    );
    assert_eq!(roll.selected(), [0]);
    assert_eq!(
        roll.announcer.take_pending_outcome().as_deref(),
        Some("No note drawn: the pointer is adding to the selection."),
        "and a click that does nothing says why"
    );
    roll.click(empty, Modifiers::NONE);
    assert_eq!(roll.notes().len(), 4, "a plain click still draws one");
    assert_eq!(roll.selected(), [3]);
}

#[test]
fn the_modifier_held_when_the_button_goes_down_decides_whatever_is_held_when_it_comes_up() {
    let mut roll = Roll::new(three_notes());
    roll.select(Selection::one(0));
    let note = roll.rect_of(2).center();
    roll.press(note, Modifiers::SHIFT);
    roll.release(note, Modifiers::NONE);
    assert_eq!(roll.selected(), [0, 2], "Shift let go before the button");
    let empty = roll.rect_of(0).center() + Vec2::new(0.0, 3.0 * KEY_HEIGHT);
    roll.press(empty, Modifiers::COMMAND);
    roll.release(empty, Modifiers::NONE);
    assert_eq!(roll.notes(), three_notes(), "and no note drawn");
    roll.press(note, Modifiers::NONE);
    roll.release(note, Modifiers::SHIFT);
    assert_eq!(
        roll.selected(),
        [2],
        "Shift pressed after the button is a plain click"
    );
    let (from, to) = roll.around(0, 0);
    roll.drag_to(from, to, Modifiers::SHIFT);
    roll.release(to, Modifiers::NONE);
    assert_eq!(roll.selected(), [0, 2], "and a drag adds as it began");
}

#[test]
fn a_note_deleted_under_a_drag_ends_the_drag_and_no_other_note_takes_its_place_in_it() {
    let mut roll = Roll::new(three_notes());
    roll.select(Selection::of(0, [0, 1]));
    let from = roll.rect_of(0).left_center() + Vec2::new(2.0, 0.0);
    roll.drag_to(from, from + Vec2::new(0.0, -KEY_HEIGHT), Modifiers::NONE);
    roll.delete();
    let survivor = three_notes()[2];
    assert_eq!(roll.notes(), [survivor]);
    // The pointer is still down and still moving: index 0 is another note now.
    let further = from + Vec2::new(40.0, -3.0 * KEY_HEIGHT);
    roll.frame(vec![egui::Event::PointerMoved(further)], Modifiers::NONE);
    roll.release(further, Modifiers::NONE);
    assert_eq!(roll.notes(), [survivor]);

    let mut roll = Roll::new(three_notes());
    let end = roll.rect_of(0).right_center() + Vec2::new(-2.0, 0.0);
    roll.drag_to(end, end + Vec2::new(16.0, 0.0), Modifiers::NONE);
    roll.delete();
    let further = end + Vec2::new(80.0, 0.0);
    roll.frame(vec![egui::Event::PointerMoved(further)], Modifiers::NONE);
    roll.release(further, Modifiers::NONE);
    assert_eq!(
        roll.notes(),
        &three_notes()[1..],
        "nor is the next note resized"
    );
}

#[test]
fn the_add_to_selection_toggle_does_what_a_held_modifier_does_with_no_key_held() {
    let mut roll = Roll::new(three_notes());
    roll.select(Selection::one(0));
    roll.state.adding_to_selection = true;
    roll.click(roll.rect_of(1).center(), Modifiers::NONE);
    assert_eq!(roll.selected(), [0, 1]);
    roll.click(roll.rect_of(0).center(), Modifiers::NONE);
    assert_eq!(roll.selected(), [1]);
    let empty = roll.rect_of(0).center() + Vec2::new(0.0, 3.0 * KEY_HEIGHT);
    roll.click(empty, Modifiers::NONE);
    assert_eq!(roll.notes(), three_notes());
    let (from, to) = roll.around(2, 2);
    roll.drag(from, to, Modifiers::NONE);
    assert_eq!(roll.selected(), [1, 2]);
}

#[test]
fn a_plain_click_on_a_note_is_that_note_alone() {
    let mut roll = Roll::new(three_notes());
    roll.select(Selection::of(0, [0, 1, 2]));
    roll.click(roll.rect_of(1).center(), Modifiers::NONE);
    assert_eq!(roll.selected(), [1]);
}

#[test]
fn dragging_one_of_several_selected_notes_moves_them_all_and_keeps_them_selected() {
    let mut roll = Roll::new(three_notes());
    roll.select(Selection::of(0, [0, 1, 2]));
    // Two points inside the middle note's start, to a snap and a half later and a key higher.
    let from = roll.rect_of(1).left_center() + Vec2::new(2.0, 0.0);
    let pixels_per_tick = roll.state.pixels_per_tick(roll.project.ticks_per_quarter);
    let to = from + Vec2::new(240.0 * pixels_per_tick, -KEY_HEIGHT);
    roll.drag(from, to, Modifiers::NONE);
    assert_eq!(
        roll.notes(),
        [
            note_at(61, 720, 240),
            note_at(63, 1_680, 240),
            note_at(65, 2_640, 240)
        ]
    );
    assert_eq!(roll.selected(), [0, 1, 2]);
    assert_eq!(
        roll.selection().cursor(),
        Some(1),
        "on the note that was held"
    );
}

#[test]
fn a_note_held_by_its_middle_stays_under_the_pointer_and_moves_only_as_far_as_it_does() {
    let long = vec![note_at(60, 480, 480), note_at(64, 1_440, 480)];
    let mut roll = Roll::new(long.clone());
    let pixels_per_tick = roll.state.pixels_per_tick(roll.project.ticks_per_quarter);
    let middle = roll.rect_of(0).center();
    roll.drag(
        middle,
        middle + Vec2::new(0.0, -KEY_HEIGHT),
        Modifiers::NONE,
    );
    assert_eq!(
        roll.notes()[0],
        note_at(61, 480, 480),
        "straight up: the start does not jump to the pointer"
    );
    let middle = roll.rect_of(0).center();
    let one_snap_earlier = middle - Vec2::new(120.0 * pixels_per_tick, 0.0);
    roll.drag(middle, one_snap_earlier, Modifiers::NONE);
    assert_eq!(
        roll.notes()[0],
        note_at(61, 360, 480),
        "a snap earlier, not later"
    );

    roll.select(Selection::of(0, [0, 1]));
    let middle = roll.rect_of(1).center();
    let two_snaps_later = middle + Vec2::new(240.0 * pixels_per_tick, 0.0);
    roll.drag(middle, two_snaps_later, Modifiers::NONE);
    assert_eq!(
        roll.notes(),
        [note_at(61, 600, 480), note_at(64, 1_680, 480)],
        "and several held by one of them go as far as the pointer went"
    );
}

#[test]
fn dragging_a_note_outside_the_selection_moves_it_alone() {
    let mut roll = Roll::new(three_notes());
    roll.select(Selection::of(0, [0, 1]));
    let from = roll.rect_of(2).left_center() + Vec2::new(2.0, 0.0);
    roll.drag(from, from + Vec2::new(0.0, -KEY_HEIGHT), Modifiers::NONE);
    assert_eq!(roll.notes()[..2], three_notes()[..2]);
    assert_eq!(roll.notes()[2], note_at(65, 2_400, 240));
    assert_eq!(roll.selected(), [2]);
}

#[test]
fn dragging_the_end_of_a_note_outside_the_selection_resizes_it_alone() {
    let mut roll = Roll::new(three_notes());
    roll.select(Selection::of(0, [0, 2]));
    let end = roll.rect_of(1).right_center() + Vec2::new(-2.0, 0.0);
    let pixels_per_tick = roll.state.pixels_per_tick(roll.project.ticks_per_quarter);
    roll.drag(
        end,
        end + Vec2::new(240.0 * pixels_per_tick, 0.0),
        Modifiers::NONE,
    );
    assert_eq!(roll.notes()[1], note_at(62, 1_440, 480));
    assert_eq!(roll.notes()[0], three_notes()[0]);
    assert_eq!(roll.selected(), [1]);
}

#[test]
fn dragging_the_end_of_one_of_several_selected_notes_resizes_them_all_and_keeps_them_selected() {
    let mut notes = three_notes();
    notes[2].duration_ticks = 480;
    let mut roll = Roll::new(notes);
    roll.select(Selection::of(0, [0, 1, 2]));
    let pixels_per_tick = roll.state.pixels_per_tick(roll.project.ticks_per_quarter);
    let durations = |roll: &Roll| -> Vec<u64> {
        roll.notes()
            .iter()
            .map(|note| note.duration_ticks)
            .collect()
    };
    let end = roll.rect_of(1).right_center() + Vec2::new(-2.0, 0.0);
    let longer = end + Vec2::new(240.0 * pixels_per_tick, 0.0);
    roll.drag(end, longer, Modifiers::NONE);
    assert_eq!(durations(&roll), [480, 480, 720]);
    assert_eq!(roll.selected(), [0, 1, 2]);
    assert_eq!(roll.selection().cursor(), Some(1));

    // The longest is dragged far shorter: all stop where the shortest is one snap long.
    let end = roll.rect_of(2).right_center() + Vec2::new(-2.0, 0.0);
    let far_back = end - Vec2::new(700.0 * pixels_per_tick, 0.0);
    roll.drag(end, far_back, Modifiers::NONE);
    assert_eq!(durations(&roll), [120, 120, 360]);
    assert_eq!(roll.selected(), [0, 1, 2]);
    assert_eq!(
        roll.notes()
            .iter()
            .map(|note| note.start_tick)
            .collect::<Vec<_>>(),
        [480, 1_440, 2_400]
    );
}

#[test]
fn the_canvas_stays_where_it_is_whatever_the_toolbar_says_about_the_selection() {
    let mut roll = Roll::new(three_notes());
    let canvas = |roll: &Roll| {
        roll.context
            .read_response(roll.state.widget_id.unwrap())
            .unwrap()
            .rect
    };
    let at_rest = canvas(&roll);
    for (selection, adding) in [
        (Selection::one(0), false),
        (Selection::of(0, [0, 1, 2]), false),
        (Selection::none(), true),
    ] {
        roll.state.adding_to_selection = adding;
        roll.select(selection.clone());
        roll.frame(vec![], Modifiers::NONE);
        assert_eq!(
            canvas(&roll),
            at_rest,
            "a canvas that moves takes the note out from under the pointer: {selection:?}"
        );
    }
}

/// Where the grid's origin is on screen, which a scroll moves.
fn grid_origin(roll: &Roll) -> Pos2 {
    roll.context
        .read_response(roll.state.widget_id.unwrap())
        .unwrap()
        .rect
        .min
        + Vec2::new(KEYBOARD_WIDTH, RULER_HEIGHT)
}

#[test]
fn a_marquee_held_at_the_edge_scrolls_the_roll_and_reaches_notes_that_were_off_screen() {
    let mut notes = three_notes();
    // Well past the 900 points the window is wide, at a pitch the drag's height covers.
    notes.push(note_at(62, 9_600, 240));
    let mut roll = Roll::new(notes.clone());
    assert!(
        roll.rect_of(3).left() > 900.0,
        "the last note is off screen"
    );
    let from = roll.around(0, 2).0;
    let pressed_on_the_grid = from - grid_origin(&roll);
    let held = Pos2::new(895.0, roll.rect_of(2).top() - 6.0);
    roll.drag_to(from, held, Modifiers::NONE);

    // A scroll is seen two frames after it is asked for: it is applied to the next frame, and
    // a widget's place is read from the frame before.
    roll.frame(vec![], Modifiers::NONE);
    roll.frame(vec![], Modifiers::NONE);
    let mut last = grid_origin(&roll).x;
    let mut steps = Vec::new();
    for _ in 0..8 {
        // The pointer stays where it is: nothing but time passes.
        roll.frame(vec![], Modifiers::NONE);
        let origin = grid_origin(&roll).x;
        steps.push(last - origin);
        last = origin;
    }
    assert!(steps[0] > 0.0, "the roll scrolls towards later notes");
    assert!(
        steps.iter().all(|step| (step - steps[0]).abs() < 0.5),
        "at a steady rate: {steps:?}"
    );
    assert_eq!(
        roll.state.marquee.unwrap().pressed,
        pressed_on_the_grid,
        "the pressed corner keeps its tick and pitch"
    );
    for _ in 0..100 {
        if roll.rect_of(3).right() < 880.0 {
            break;
        }
        roll.frame(vec![], Modifiers::NONE);
    }
    roll.release(held, Modifiers::NONE);
    assert_eq!(roll.selected(), [0, 1, 2, 3]);
    assert_eq!(roll.notes(), notes);

    roll.frame(vec![], Modifiers::NONE);
    roll.frame(vec![], Modifiers::NONE);
    let rested = grid_origin(&roll);
    roll.frame(vec![], Modifiers::NONE);
    roll.frame(vec![], Modifiers::NONE);
    assert_eq!(grid_origin(&roll), rested, "let go, it stops");
}

#[test]
fn a_marquee_scrolls_up_and_only_the_way_it_is_dragged() {
    let mut roll = Roll::new(three_notes());
    let start = grid_origin(&roll);
    let top = roll
        .context
        .read_response(roll.state.widget_id.unwrap())
        .unwrap()
        .interact_rect
        .top()
        + RULER_HEIGHT;
    // Pressed beside the top edge and dragged away from it: near the edge, not towards it.
    let still_near = Pos2::new(700.0, top + 14.0);
    roll.drag_to(Pos2::new(700.0, top + 2.0), still_near, Modifiers::NONE);
    assert!(roll.state.marquee.is_some());
    for _ in 0..4 {
        roll.frame(vec![], Modifiers::NONE);
    }
    assert_eq!(grid_origin(&roll), start);
    // Then up past the top of the roll: higher pitches come in, and nothing moves sideways.
    roll.frame(
        vec![egui::Event::PointerMoved(Pos2::new(700.0, 2.0))],
        Modifiers::NONE,
    );
    for _ in 0..4 {
        roll.frame(vec![], Modifiers::NONE);
    }
    let scrolled = grid_origin(&roll);
    assert!(scrolled.y > start.y, "{start:?} then {scrolled:?}");
    assert_eq!(scrolled.x, start.x);
}

#[test]
fn a_marquee_that_scrolled_too_far_scrolls_back_when_the_pointer_turns_round() {
    let mut notes = three_notes();
    notes.push(note_at(62, 9_600, 240));
    let mut roll = Roll::new(notes);
    let from = roll.around(0, 2).0;
    let height = roll.rect_of(2).top() - 6.0;
    roll.drag_to(from, Pos2::new(895.0, height), Modifiers::NONE);
    for _ in 0..30 {
        roll.frame(vec![], Modifiers::NONE);
    }
    let overshot = grid_origin(&roll).x;
    let marquee = roll.state.marquee.unwrap();
    assert!(
        overshot + marquee.pressed.x < 0.0,
        "the pressed corner is off the screen"
    );
    roll.frame(
        vec![egui::Event::PointerMoved(Pos2::new(64.0, height))],
        Modifiers::NONE,
    );
    for _ in 0..5 {
        roll.frame(vec![], Modifiers::NONE);
    }
    assert!(
        grid_origin(&roll).x > overshot,
        "earlier notes come back in"
    );
}

/// The roll with a finger as its pointer.
fn touched(notes: Vec<Note>) -> Roll {
    let roll = Roll::new(notes);
    let feed = crate::fingers::feed(&roll.context);
    feed.finger(1, crate::fingers::FingerPhase::Pressed, Pos2::ZERO);
    feed.finger(1, crate::fingers::FingerPhase::Lifted, Pos2::ZERO);
    let mut roll = roll;
    // The sizes change once nothing is pressed, and the notes' place with them.
    roll.frame(vec![], Modifiers::NONE);
    roll.frame(vec![], Modifiers::NONE);
    roll.frame(vec![], Modifiers::NONE);
    roll
}

#[test]
fn a_finger_scrolls_by_empty_space_and_selects_there_only_while_adding() {
    let mut roll = touched(three_notes());
    let before = roll.rect_of(0);
    let from = roll.rect_of(1).center() + Vec2::new(0.0, 80.0);
    let by = Vec2::new(-90.0, -40.0);
    roll.drag(from, from + by, Modifiers::NONE);
    // What scrolled is drawn in the next frame, and read from the one before.
    roll.frame(vec![], Modifiers::NONE);
    roll.frame(vec![], Modifiers::NONE);
    let moved = roll.rect_of(0).min - before.min;
    assert!((moved - by).length() < 2.0, "the notes went {moved:?}");
    assert_eq!(roll.selected(), [0usize; 0]);
    assert_eq!(roll.notes(), three_notes(), "and nothing was drawn");
    roll.state.adding_to_selection = true;
    let (from, to) = roll.around(1, 1);
    let far = Vec2::new(-20.0, 20.0);
    roll.drag(from + far, to, Modifiers::NONE);
    assert_eq!(roll.selected(), [1]);
}

#[test]
fn a_finger_takes_the_nearest_note_and_one_it_misses_by_more_is_drawn() {
    let mut roll = touched(three_notes());
    let beside = roll.rect_of(1).right_center() + Vec2::new(18.0, 0.0);
    roll.click(beside, Modifiers::NONE);
    assert_eq!(roll.selected(), [1]);
    assert_eq!(roll.notes().len(), 3);
    // Between two notes of a chord it is the nearer.
    let mut chord = touched(vec![note_at(60, 480, 240), note_at(63, 480, 240)]);
    let nearer = chord.rect_of(1).center_bottom() + Vec2::new(0.0, 8.0);
    chord.click(nearer, Modifiers::NONE);
    assert_eq!(chord.selected(), [1]);
    let away = roll.rect_of(1).right_center() + Vec2::new(60.0, 60.0);
    roll.click(away, Modifiers::NONE);
    assert_eq!(roll.notes().len(), 4);
}

#[test]
fn a_finger_resizes_only_the_cursors_note_and_only_past_its_middle() {
    for (chosen, along, resizes) in [(false, 0.9, false), (true, 0.9, true), (true, 0.4, false)] {
        let mut roll = touched(three_notes());
        if chosen {
            roll.select(Selection::one(0));
        }
        let note = roll.rect_of(0);
        let at = Pos2::new(note.left() + note.width() * along, note.center().y);
        roll.drag(at, at + Vec2::new(64.0, 0.0), Modifiers::NONE);
        let after = roll.notes()[0];
        assert_eq!(
            (after.start_tick == 480, after.duration_ticks > 240),
            (resizes, resizes),
            "chosen {chosen}, {along} along it: {after:?}"
        );
    }
}

#[test]
fn a_note_a_finger_takes_from_beside_it_moves_and_resizes_only_as_far_as_the_finger() {
    for above in [18.0, -18.0] {
        let mut roll = touched(three_notes());
        let from = roll.rect_of(1).center() + Vec2::new(0.0, above);
        roll.drag(from, from + Vec2::new(64.0, 0.0), Modifiers::NONE);
        let moved = roll.notes()[1];
        assert_eq!(moved.pitch, 62, "taken from {above} away");
        assert!(moved.start_tick > 1_440, "taken from {above} away");
    }
    // From before its start, as from inside it.
    let mut starts = Vec::new();
    for before in [16.0, 0.0] {
        let mut roll = touched(three_notes());
        let from = roll.rect_of(1).left_center() + Vec2::new(2.0 - before, 0.0);
        roll.drag(from, from + Vec2::new(64.0, 0.0), Modifiers::NONE);
        starts.push(roll.notes()[1].start_tick);
    }
    assert_eq!(starts[0], starts[1]);
    let mut lengths = Vec::new();
    for past in [-6.0, 0.0, 16.0] {
        let mut roll = touched(three_notes());
        roll.select(Selection::one(0));
        let from = roll.rect_of(0).right_center() + Vec2::new(past, 0.0);
        roll.drag(from, from + Vec2::new(32.0, 0.0), Modifiers::NONE);
        lengths.push(roll.notes()[0].duration_ticks);
    }
    assert!(
        lengths[0] > 240 && lengths.iter().all(|one| *one == lengths[0]),
        "{lengths:?}"
    );
}

#[test]
fn a_note_drawn_longer_than_it_is_grows_only_as_far_as_the_finger_goes() {
    let mut notes = three_notes();
    notes.truncate(1);
    (notes[0].start_tick, notes[0].duration_ticks) = (0, 1);
    let mut roll = touched(notes);
    roll.state.zoom = 0.25;
    roll.frame(vec![], Modifiers::NONE);
    roll.frame(vec![], Modifiers::NONE);
    roll.select(Selection::one(0));
    let from = roll.rect_of(0).right_center();
    roll.drag(from, from + Vec2::new(12.0, 0.0), Modifiers::NONE);
    assert_eq!(roll.notes()[0].duration_ticks, 360);
}

#[test]
fn a_finger_beside_the_ruler_or_the_keys_takes_no_note_that_is_hidden_under_them() {
    for (hidden_by_the_ruler, short_of, within) in [
        (true, 8.0, 6.0),
        (false, 8.0, 6.0),
        (true, 0.0, 6.0),
        (false, 0.0, 6.0),
        (true, 0.0, 0.5),
    ] {
        let mut roll = touched(three_notes());
        let board = roll
            .context
            .read_response(roll.state.widget_id.unwrap())
            .unwrap();
        let seen = board.interact_rect.min + Vec2::new(KEYBOARD_WIDTH, RULER_HEIGHT);
        let note = roll.rect_of(0);
        // Its last edge before what is in sight, or just at it.
        let by = if hidden_by_the_ruler {
            Vec2::new(0.0, seen.y - short_of - note.bottom())
        } else {
            Vec2::new(seen.x - short_of - note.right(), 0.0)
        };
        let from = Pos2::new(700.0, 500.0);
        roll.drag(from, from + by, Modifiers::NONE);
        roll.frame(vec![], Modifiers::NONE);
        roll.frame(vec![], Modifiers::NONE);
        let note = roll.rect_of(0);
        let beside = if hidden_by_the_ruler {
            Pos2::new(note.center().x, note.bottom() + short_of + within)
        } else {
            Pos2::new(note.right() + short_of + within, note.center().y)
        };
        roll.drag(beside, beside + Vec2::new(40.0, 40.0), Modifiers::NONE);
        assert_eq!(
            roll.notes(),
            three_notes(),
            "ruler {hidden_by_the_ruler}: {note}"
        );
    }
}
