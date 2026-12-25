//! The automation lane in the whole application: its keys in the ordered dispatch, its cursor
//! through undo, its pointer and field gestures as single undo entries, its buttons and its names.

use eframe::egui::accesskit;
use evil_project::{MixerParameter, PitchBend};

use super::test_harness::*;
use super::*;
use crate::lane::{LaneKind, LanePoint, Scale};
use crate::regions::Region;

const DELETE: egui::Key = egui::Key::Delete;
const UNDO: egui::Key = egui::Key::Z;

fn bend(tick: u64, value: i16) -> PitchBend {
    PitchBend { tick, value }
}

/// Two notes and the pitch bends given, with the Automation panel shown on its pitch-bend lane.
fn lane_harness(bends: &[PitchBend]) -> Harness {
    let mut project = project_with(&[&[note_at(60, 0, 480), note_at(62, 480, 480)]]);
    project.tracks[0].pitch_bends = bends.to_vec();
    shown(project)
}

fn shown(project: Project) -> Harness {
    let mut harness = Harness::new(project);
    harness.app.show_automation = true;
    harness.run(vec![]);
    harness.run(vec![]);
    harness
}

fn bends(harness: &Harness) -> Vec<(u64, i16)> {
    harness.app.project.tracks[harness.app.roll.selected_track]
        .pitch_bends
        .iter()
        .map(|bend| (bend.tick, bend.value))
        .collect()
}

fn is_a_lane(node: &accesskit::Node) -> bool {
    node.role() == accesskit::Role::Canvas
        && node.label().is_some_and(|label| {
            label.starts_with(crate::speech::AUTOMATION_LANE)
                || label.starts_with(crate::speech::MIXER_AUTOMATION_LANE)
        })
}

/// The lane's node in last frame's tree.
fn lane_node(harness: &Harness) -> (accesskit::NodeId, accesskit::Node) {
    harness
        .output
        .platform_output
        .accesskit_update
        .iter()
        .flat_map(|update| update.nodes.iter())
        .find(|(_, node)| is_a_lane(node))
        .cloned()
        .expect("a lane is drawn")
}

fn lane_name(harness: &Harness) -> String {
    lane_node(harness).1.label().unwrap_or_default().to_owned()
}

fn focus_lane(harness: &mut Harness) {
    let lane = lane_node(harness).0;
    harness.action(lane, accesskit::Action::Focus, None);
    harness.run(vec![]);
    assert!(lane_focused(harness), "the lane takes focus");
}

fn lane_focused(harness: &Harness) -> bool {
    harness.app.automation.editor.widget_id.is_some()
        && harness.focused() == harness.app.automation.editor.widget_id
}

fn lane_cursor(harness: &Harness) -> Option<usize> {
    let app = &harness.app;
    let context = piano_roll::sequence_context(&app.project, &app.roll, app.document);
    let lane = automation::lane_context(&app.project, context, &app.automation)?;
    app.automation.editor.cursor.index(lane)
}

fn focused_region(harness: &Harness) -> Option<Region> {
    crate::regions::region_of(&harness.context, harness.focused()?)
}

fn choose(harness: &mut Harness, lane: LaneKind) {
    harness.app.automation.choose(lane);
    harness.run(vec![]);
    harness.run(vec![]);
}

/// Where a point is drawn on the lane, on screen.
fn on_screen(
    harness: &Harness,
    tick: u64,
    value: f64,
    range: std::ops::RangeInclusive<f64>,
) -> egui::Pos2 {
    let bounds = lane_node(harness).1.bounds().expect("the lane has bounds");
    let rect = egui::Rect::from_min_max(
        egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
        egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
    );
    let pixels_per_tick = harness
        .app
        .roll
        .pixels_per_tick(harness.app.project.ticks_per_quarter);
    Scale::new(rect, pixels_per_tick, range).point_position(LanePoint { tick, value })
}

fn bend_on_screen(harness: &Harness, tick: u64, value: i16) -> egui::Pos2 {
    on_screen(harness, tick, f64::from(value), -8192.0..=8191.0)
}

fn pointer(position: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos: position,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

fn click_at(harness: &mut Harness, position: egui::Pos2) {
    harness.run(vec![
        egui::Event::PointerMoved(position),
        pointer(position, true),
    ]);
    harness.run(vec![pointer(position, false)]);
}

/// Clicks a lane's point and shows that only the focused lane takes Delete: with focus on the
/// roll and the pointer still over the lane, Delete removes nothing of the lane's; clicked again,
/// the lane deletes its point.
fn delete_follows_focus(
    harness: &mut Harness,
    position: egui::Pos2,
    point_count: fn(&Harness) -> usize,
) {
    click_at(harness, position);
    assert!(lane_focused(harness), "a click focuses the lane");
    assert_eq!(lane_cursor(harness), Some(0), "and selects the point");
    harness.focus_roll();
    harness.run(vec![egui::Event::PointerMoved(position), plain(DELETE)]);
    assert_eq!(
        point_count(harness),
        1,
        "a hovered lane without focus takes no Delete"
    );
    click_at(harness, position);
    harness.run(vec![plain(DELETE)]);
    assert_eq!(
        point_count(harness),
        0,
        "the focused lane deletes its selected point"
    );
}

#[test]
fn the_automation_lane_takes_delete_only_with_focus_which_a_click_gives_it() {
    let mut harness = lane_harness(&[bend(480, 0)]);
    let position = bend_on_screen(&harness, 480, 0);
    delete_follows_focus(&mut harness, position, |harness| bends(harness).len());
}

#[test]
fn the_mixer_lane_takes_delete_only_with_focus_which_a_click_gives_it() {
    let mut project = project_with(&[&[note_at(60, 0, 480)]]);
    project.tracks[0]
        .mixer_automation
        .push(evil_project::MixerAutomationEvent {
            tick: 480,
            parameter: MixerParameter::Gain,
            value: 0.5,
        });
    let mut harness = shown(project);
    choose(&mut harness, LaneKind::Mixer(MixerParameter::Gain));
    let position = on_screen(&harness, 480, 0.5, 0.0..=1.0);
    delete_follows_focus(&mut harness, position, |harness| {
        harness.app.project.tracks[0].mixer_automation.len()
    });
}

#[test]
fn delete_goes_only_to_the_focused_editor_of_the_two() {
    let mut harness = lane_harness(&[bend(0, 0), bend(480, 1024)]);
    focus_lane(&mut harness);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![plain(DELETE)]);
    assert_eq!(harness.notes(0), &[note_at(62, 480, 480)]);
    assert_eq!(
        bends(&harness).len(),
        2,
        "the roll's Delete leaves the lane"
    );
    focus_lane(&mut harness);
    assert_eq!(lane_cursor(&harness), Some(0), "the lane kept its cursor");
    harness.run(vec![plain(DELETE)]);
    assert_eq!(bends(&harness), [(480, 1024)]);
    assert_eq!(
        harness.notes(0).len(),
        1,
        "the lane's Delete leaves the roll"
    );
}

#[test]
fn the_lane_is_reached_by_tab_from_the_roll_and_names_its_cursors_point() {
    let mut harness = lane_harness(&[bend(0, 0), bend(480, 1024)]);
    assert_eq!(lane_name(&harness), "Automation lane, Pitch bend, 2 points");
    harness.focus_roll();
    // The panel is under the roll and the note inspector, and Tab reaches it after both.
    for _ in 0..20 {
        if lane_focused(&harness) {
            break;
        }
        harness.key(plain(egui::Key::Tab));
    }
    assert!(lane_focused(&harness), "Tab reaches the lane");
    harness.key(plain(egui::Key::End));
    assert_eq!(
        lane_name(&harness),
        "Automation lane, Pitch bend, point 2 of 2, bar 1 beat 2, bend 1024"
    );
    harness.key(plain(egui::Key::Home));
    assert!(lane_name(&harness).contains("point 1 of 2"));
    harness.key(press(egui::Key::ArrowUp, egui::Modifiers::SHIFT));
    assert_eq!(bends(&harness)[0], (0, 1024));
    assert!(lane_name(&harness).ends_with("bend 1024"));
    harness.key(press(egui::Key::ArrowRight, CONTROL));
    assert!(
        lane_name(&harness).contains("point 1 of 2, bar 1 beat 1.25"),
        "{}",
        lane_name(&harness)
    );
    assert!(
        !harness.app.status.contains("note"),
        "{}",
        harness.app.status
    );
    assert_eq!(bends(&harness), [(120, 1024), (480, 1024)]);
}

#[test]
fn a_held_nudge_is_one_undo_entry_and_its_undo_keeps_the_cursor() {
    let mut harness = lane_harness(&[bend(0, 0), bend(480, 0)]);
    focus_lane(&mut harness);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run_holding(vec![plain(egui::Key::ArrowUp)]);
    harness.run_holding(vec![repeat(egui::Key::ArrowUp)]);
    harness.run_holding(vec![repeat(egui::Key::ArrowUp)]);
    harness.run(vec![release(egui::Key::ArrowUp)]);
    assert_eq!(bends(&harness)[1], (480, 384));
    harness.run(vec![press(UNDO, CONTROL)]);
    assert_eq!(bends(&harness), [(0, 0), (480, 0)], "one undo for the hold");
    assert_eq!(lane_cursor(&harness), Some(1));
    harness.run(vec![plain(egui::Key::ArrowUp)]);
    assert_eq!(
        bends(&harness)[1],
        (480, 128),
        "Up after the undo raises the point the cursor was on"
    );
}

#[test]
fn delete_and_undo_in_one_frame_run_in_the_order_they_arrived() {
    let mut harness = lane_harness(&[bend(0, 0), bend(480, 512)]);
    focus_lane(&mut harness);
    harness.run(vec![plain(egui::Key::End)]);
    harness.run(vec![plain(DELETE), press(UNDO, CONTROL)]);
    assert_eq!(
        bends(&harness),
        [(0, 0), (480, 512)],
        "deleted, then undone"
    );
    assert_eq!(
        lane_cursor(&harness),
        Some(1),
        "the cursor back on its point"
    );

    harness.run(vec![plain(egui::Key::ArrowUp)]);
    assert_eq!(bends(&harness)[1], (480, 640));
    harness.run(vec![press(UNDO, CONTROL), plain(DELETE)]);
    assert_eq!(
        bends(&harness),
        [(0, 0)],
        "the raise undone, then the point deleted"
    );
    harness.run(vec![press(UNDO, CONTROL)]);
    assert_eq!(bends(&harness), [(0, 0), (480, 512)]);

    harness.run(vec![plain(egui::Key::ArrowUp)]);
    harness.run(vec![press(UNDO, CONTROL), plain(egui::Key::ArrowUp)]);
    assert_eq!(bends(&harness)[1], (480, 640), "undone, then raised again");
    harness.run(vec![press(UNDO, CONTROL)]);
    assert_eq!(bends(&harness)[1], (480, 512));
}

#[test]
fn a_lane_key_after_an_undo_that_changed_the_sequence_shown_is_not_the_lanes() {
    let mut project = project_with(&[&[note_at(60, 0, 480)], &[note_at(64, 0, 480)]]);
    project.tracks[0].pitch_bends = vec![bend(0, 0)];
    project.tracks[1].pitch_bends = vec![bend(0, 0)];
    let mut harness = shown(project);
    harness.app.roll.select_track(1);
    harness.run(vec![]);
    focus_lane(&mut harness);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![plain(egui::Key::ArrowUp)]);
    assert_eq!(harness.app.project.tracks[1].pitch_bends[0].value, 128);
    harness.app.roll.select_track(0);
    harness.run(vec![]);
    focus_lane(&mut harness);
    harness.run(vec![press(UNDO, CONTROL), plain(egui::Key::ArrowUp)]);
    assert_eq!(
        harness.app.roll.selected_track, 1,
        "the undo went back to track 2"
    );
    assert_eq!(
        harness.app.project.tracks[1].pitch_bends[0].value, 0,
        "the Up after it did not reach the lane it showed"
    );
    assert_eq!(harness.app.project.tracks[0].pitch_bends[0].value, 0);
}

#[test]
fn escape_clears_the_cursor_and_keeps_focus_then_leaves_without_one() {
    let mut harness = lane_harness(&[bend(0, 0)]);
    focus_lane(&mut harness);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![plain(egui::Key::Escape)]);
    assert_eq!(lane_cursor(&harness), None);
    assert!(lane_focused(&harness), "Escape with a cursor is the lane's");
    assert!(
        harness
            .announcements()
            .contains(&"No point selected.".to_owned()),
        "{:?}",
        harness.announcements()
    );
    harness.key(plain(egui::Key::Escape));
    assert!(
        !lane_focused(&harness),
        "Escape without one leaves the lane"
    );
    assert_eq!(bends(&harness), [(0, 0)]);
}

#[test]
fn a_lanes_keys_are_refused_while_a_list_is_open() {
    let mut harness = lane_harness(&[bend(0, 0)]);
    focus_lane(&mut harness);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    let lane = harness.app.automation.editor.widget_id.unwrap();
    harness.click("Automation lane kind");
    harness.run(vec![]);
    assert!(
        egui::Popup::is_any_open(&harness.context),
        "the list is open"
    );
    harness
        .context
        .memory_mut(|memory| memory.request_focus(lane));
    harness.run(vec![plain(DELETE)]);
    assert_eq!(
        bends(&harness),
        [(0, 0)],
        "nothing behind the list hears Delete"
    );
}

#[test]
fn a_list_item_chosen_by_a_press_closes_the_list_and_the_next_frames_key_reaches_the_lane() {
    let mut harness = lane_harness(&[bend(0, 0)]);
    focus_lane(&mut harness);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    let lane = harness.app.automation.editor.widget_id.unwrap();
    harness.click("Automation lane kind");
    harness.run(vec![]);
    assert!(
        egui::Popup::is_any_open(&harness.context),
        "the list is open"
    );
    harness.click("Pitch bend");
    assert!(
        !egui::Popup::is_any_open(&harness.context),
        "the press left the list open"
    );
    harness
        .context
        .memory_mut(|memory| memory.request_focus(lane));
    harness.run(vec![plain(DELETE)]);
    assert_eq!(
        bends(&harness),
        [],
        "the lane did not take the Delete sent in the frame after the choice"
    );
}

#[test]
fn an_edit_then_another_lane_then_undo_restores_the_edit_and_resets_nothing() {
    let mut harness = lane_harness(&[bend(0, 0)]);
    focus_lane(&mut harness);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![plain(egui::Key::ArrowUp)]);
    choose(&mut harness, LaneKind::Controller { number: 1 });
    harness.run(vec![press(UNDO, CONTROL)]);
    harness.run(vec![]);
    assert_eq!(bends(&harness), [(0, 0)]);
    assert!(
        !harness
            .announcements()
            .contains(&"The selection was reset.".to_owned())
    );
    assert_eq!(
        lane_name(&harness),
        "Automation lane, CC 1, 0 points",
        "the lane chosen stays"
    );
}

#[test]
fn redo_after_undoing_a_take_puts_the_lanes_cursor_back_on_its_point() {
    use crate::recording::{InputEvent, Recorder, RecordingTarget};

    let mut harness = lane_harness(&[bend(480, 100), bend(960, 200)]);
    focus_lane(&mut harness);
    harness.run(vec![plain(egui::Key::End)]);
    assert_eq!(lane_cursor(&harness), Some(1));
    harness.app.recording_snapshot = Some(harness.app.editor_snapshot());
    let mut recorder = Recorder::new(RecordingTarget::Track(0), 0, 1_920, None);
    let project = harness.app.project.clone();
    recorder.input(InputEvent::PitchBend { value: 300 }, 0, &project);
    harness.app.recorder = Some(recorder);
    harness.app.recording_started_at = Some(std::time::Instant::now());
    harness.run(vec![press(UNDO, CONTROL)]);
    assert_eq!(
        bends(&harness),
        [(480, 100), (960, 200)],
        "the take was undone"
    );
    harness.run(vec![press(egui::Key::Y, CONTROL)]);
    assert_eq!(bends(&harness).len(), 3, "the take is back");
    let cursor = lane_cursor(&harness).expect("a cursor after redo");
    assert_eq!(bends(&harness)[cursor], (960, 200));
}

#[test]
fn a_pointer_drag_over_three_frames_is_one_undo_entry() {
    let mut harness = lane_harness(&[bend(480, 0)]);
    let start = bend_on_screen(&harness, 480, 0);
    harness.run(vec![egui::Event::PointerMoved(start), pointer(start, true)]);
    for step in 1..=3 {
        harness.run(vec![egui::Event::PointerMoved(
            start + egui::vec2(0.0, -10.0 * step as f32),
        )]);
    }
    harness.run(vec![pointer(start + egui::vec2(0.0, -30.0), false)]);
    assert_ne!(bends(&harness), [(480, 0)], "the drag moved the point");
    harness.run(vec![press(UNDO, CONTROL)]);
    assert_eq!(bends(&harness), [(480, 0)], "one undo for the drag");
}

#[test]
fn an_undo_or_redo_during_a_drag_ends_the_drag_and_the_pointer_moves_nothing_after_it() {
    let mut harness = lane_harness(&[bend(480, 0)]);
    let start = bend_on_screen(&harness, 480, 0);
    let dragged_to = start + egui::vec2(0.0, -20.0);
    // A click first: the cursor is on the point before the drag, so undo restores it there.
    click_at(&mut harness, start);
    assert_eq!(lane_cursor(&harness), Some(0));
    harness.run(vec![egui::Event::PointerMoved(start), pointer(start, true)]);
    harness.run(vec![egui::Event::PointerMoved(dragged_to)]);
    let dragged = bends(&harness);
    assert_ne!(dragged, [(480, 0)], "the drag moved the point");

    harness.run(vec![press(UNDO, CONTROL)]);
    assert_eq!(bends(&harness), [(480, 0)], "undo puts the point back");
    harness.run(vec![egui::Event::PointerMoved(
        start + egui::vec2(0.0, -40.0),
    )]);
    assert_eq!(
        bends(&harness),
        [(480, 0)],
        "the held pointer moves nothing"
    );

    harness.run(vec![press(UNDO, CONTROL | egui::Modifiers::SHIFT)]);
    assert_eq!(bends(&harness), dragged, "redo gives the drag's edit back");
    harness.run(vec![egui::Event::PointerMoved(start)]);
    assert_eq!(
        bends(&harness),
        dragged,
        "and the held pointer moves nothing"
    );
    harness.run(vec![pointer(start, false)]);
    assert_eq!(bends(&harness), dragged, "nor does letting go");
}

/// What each frame of a drag from `start` through `path` announces, then the release's frame and
/// the frame after it.
fn said_through_a_drag(
    harness: &mut Harness,
    start: egui::Pos2,
    path: &[egui::Vec2],
) -> (Vec<Option<String>>, Vec<Option<String>>) {
    use super::front_end_tests::spoken;
    // A click first, so the focus's own arrival is said before the drag.
    click_at(harness, start);
    spoken(harness, vec![]);
    harness.time += 1.0;
    spoken(
        harness,
        vec![egui::Event::PointerMoved(start), pointer(start, true)],
    );
    let dragged = path
        .iter()
        .map(|offset| {
            spoken(harness, vec![egui::Event::PointerMoved(start + *offset)]).announcement
        })
        .collect();
    let end = start + *path.last().expect("a drag moves");
    let released = spoken(harness, vec![pointer(end, false)]).announcement;
    let after = spoken(harness, vec![]).announcement;
    (dragged, vec![released, after])
}

#[test]
fn a_dragged_point_says_nothing_until_it_is_let_go_and_then_where_it_is() {
    let mut harness = super::front_end_tests::browser({
        let mut project = project_with(&[&[note_at(60, 0, 480)]]);
        project.tracks[0].pitch_bends = vec![bend(480, 0)];
        project
    });
    harness.app.show_automation = true;
    harness.run(vec![]);
    harness.run(vec![]);
    let start = bend_on_screen(&harness, 480, 0);
    let path: Vec<_> = (1..=8)
        .map(|step| egui::vec2(0.0, -4.0 * step as f32))
        .collect();
    let (dragged, ended) = said_through_a_drag(&mut harness, start, &path);
    assert_ne!(bends(&harness), [(480, 0)], "the drag moved the point");
    assert_eq!(dragged, vec![None; 8]);
    let value = bends(&harness)[0].1.to_string();
    let said: Vec<_> = ended.into_iter().flatten().collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains(&value), "{said:?} says {value}");
}

#[test]
fn a_dragged_note_says_nothing_until_it_is_let_go_and_then_where_it_is() {
    let mut harness = super::front_end_tests::browser(project_with(&[&[note_at(60, 0, 480)]]));
    super::front_end_tests::focus_roll_in_the_browser(&mut harness);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![]);
    let roll = harness.app.roll.widget_id.expect("the roll is drawn");
    let bounds = harness.node_of(roll).unwrap().bounds().unwrap();
    let board = egui::Rect::from_min_max(
        egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
        egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
    );
    let pixels_per_tick = harness
        .app
        .roll
        .pixels_per_tick(harness.app.project.ticks_per_quarter);
    let start = piano_roll::note_center(&harness.notes(0)[0], board, pixels_per_tick);
    let path: Vec<_> = (1..=8)
        .map(|step| egui::vec2(0.0, -5.0 * step as f32))
        .collect();
    let (dragged, ended) = said_through_a_drag(&mut harness, start, &path);
    assert_ne!(harness.notes(0)[0].pitch, 60, "the drag moved the note");
    assert_eq!(dragged, vec![None; 8]);
    let said: Vec<_> = ended.into_iter().flatten().collect();
    assert_eq!(said.len(), 1, "{said:?}");
}

/// The lane's ticks, failing if two points share one.
fn distinct_ticks(harness: &Harness) -> Vec<u64> {
    let ticks: Vec<_> = bends(harness).iter().map(|(tick, _)| *tick).collect();
    assert!(ticks.windows(2).all(|pair| pair[0] < pair[1]), "{ticks:?}");
    ticks
}

#[test]
fn a_dragged_point_waits_beside_a_tick_another_holds_and_goes_on_past_it() {
    let mut harness = lane_harness(&[bend(0, 0), bend(480, 1024), bend(960, 0)]);
    let from = bend_on_screen(&harness, 0, 0);
    let over = bend_on_screen(&harness, 480, 0);
    let past = bend_on_screen(&harness, 720, 0);
    harness.run(vec![egui::Event::PointerMoved(from), pointer(from, true)]);
    harness.run(vec![egui::Event::PointerMoved(over)]);
    assert_eq!(distinct_ticks(&harness), [0, 480, 960], "it waits");
    harness.run(vec![egui::Event::PointerMoved(past)]);
    assert_eq!(distinct_ticks(&harness), [480, 720, 960], "it goes on");
    harness.run(vec![pointer(past, false)]);
    assert_eq!(distinct_ticks(&harness), [480, 720, 960]);
}

#[test]
fn a_click_at_a_tick_that_holds_a_point_selects_it_and_adds_none() {
    let mut harness = lane_harness(&[bend(0, 0), bend(480, 0)]);
    let above = bend_on_screen(&harness, 480, 6_000);
    click_at(&mut harness, above);
    assert_eq!(bends(&harness), [(0, 0), (480, 0)]);
    assert_eq!(lane_cursor(&harness), Some(1));
}

#[test]
fn a_tick_typed_where_another_point_is_takes_the_nearest_free_tick_and_says_so() {
    let mut harness = lane_harness(&[bend(0, 0), bend(480, 1024)]);
    harness.click("Next point");
    harness.run(vec![]);
    let tick_field = harness.node("Point tick").0;
    harness.action(tick_field, accesskit::Action::Focus, None);
    harness.run(vec![egui::Event::Text("480".into())]);
    harness.run(vec![plain(egui::Key::Enter)]);
    assert_eq!(bends(&harness), [(480, 1024), (481, 0)]);
    let said = points_said(&harness, 2);
    assert_eq!(said.len(), 1, "{:?}", harness.announcements());
    assert!(said[0].starts_with("Point 2 of 2, "), "{said:?}");
}

#[test]
fn a_dragged_value_field_is_one_undo_entry() {
    let mut harness = lane_harness(&[bend(480, 0)]);
    focus_lane(&mut harness);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(vec![]);
    let bounds = harness.node("Point value").1.bounds().unwrap();
    let start = egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    harness.run(vec![egui::Event::PointerMoved(start), pointer(start, true)]);
    for step in 1..=3 {
        harness.run(vec![egui::Event::PointerMoved(
            start + egui::vec2(10.0 * step as f32, 0.0),
        )]);
    }
    harness.run(vec![pointer(start + egui::vec2(30.0, 0.0), false)]);
    assert!(bends(&harness)[0].1 > 0, "the drag raised the value");
    harness.run(vec![press(UNDO, CONTROL)]);
    assert_eq!(bends(&harness), [(480, 0)], "one undo for the drag");
}

/// The announcements that describe a point of a lane of `count` points.
fn points_said(harness: &Harness, count: usize) -> Vec<String> {
    let ending = format!(" of {count}, ");
    harness
        .announcements()
        .into_iter()
        .filter(|text| text.starts_with("Point ") && text.contains(&ending))
        .collect()
}

#[test]
fn a_typed_tick_or_value_says_where_the_point_went_once_when_the_edit_ends() {
    let mut harness = lane_harness(&[bend(0, 0), bend(480, 1024)]);
    harness.click("Next point");
    harness.run(vec![]);
    assert_eq!(lane_cursor(&harness), Some(0));

    // The first point is typed past the second: it becomes the second.
    let tick_field = harness.node("Point tick").0;
    harness.action(tick_field, accesskit::Action::Focus, None);
    harness.run(vec![egui::Event::Text("960".into())]);
    assert_eq!(bends(&harness), [(480, 1024), (960, 0)]);
    assert!(
        points_said(&harness, 2).is_empty(),
        "nothing is said of the point while the field is edited: {:?}",
        harness.announcements()
    );
    harness.run(vec![plain(egui::Key::Enter)]);
    let said = points_said(&harness, 2);
    assert_eq!(said.len(), 1, "{:?}", harness.announcements());
    assert!(said[0].starts_with("Point 2 of 2, "), "{said:?}");
    harness.run(vec![]);
    assert!(points_said(&harness, 2).is_empty(), "and it is said once");

    let value_field = harness.node("Point value").0;
    harness.action(value_field, accesskit::Action::Focus, None);
    harness.run(vec![egui::Event::Text("2048".into())]);
    harness.run(vec![plain(egui::Key::Enter)]);
    assert_eq!(bends(&harness), [(480, 1024), (960, 2048)]);
    let said = points_said(&harness, 2);
    assert_eq!(said.len(), 1, "{:?}", harness.announcements());
    assert!(said[0].contains("2048"), "{said:?}");
}

#[test]
fn a_point_value_set_by_a_screen_reader_is_said_at_once() {
    let mut harness = lane_harness(&[bend(480, 0)]);
    harness.click("Next point");
    harness.run(vec![]);
    let value_field = harness.node("Point value").0;
    harness.action(
        value_field,
        accesskit::Action::SetValue,
        Some(accesskit::ActionData::NumericValue(512.0)),
    );
    assert_eq!(bends(&harness), [(480, 512)]);
    let said = points_said(&harness, 1);
    assert_eq!(said.len(), 1, "{:?}", harness.announcements());
    assert!(said[0].contains("512"), "{said:?}");
}

#[test]
fn each_button_runs_its_command_says_the_point_and_refuses_with_a_reason() {
    let mut harness = lane_harness(&[bend(0, 0), bend(480, 1024)]);
    for refused in ["Point earlier", "Point later", "Delete point"] {
        assert!(!harness.enabled(refused), "{refused}");
        assert_eq!(
            harness.node(refused).1.description(),
            Some("Select a point first."),
            "{refused}"
        );
    }
    harness.click("Next point");
    assert_eq!(lane_cursor(&harness), Some(0));
    assert!(
        harness
            .announcements()
            .iter()
            .any(|text| text.starts_with("Point 1 of 2, ")),
        "{:?}",
        harness.announcements()
    );
    assert!(
        !lane_focused(&harness),
        "a button leaves focus where it was"
    );
    harness.run(vec![]);
    harness.click("Point later");
    assert_eq!(bends(&harness), [(120, 0), (480, 1024)]);
    harness.run(vec![]);
    harness.click("Point earlier");
    assert_eq!(bends(&harness), [(0, 0), (480, 1024)]);
    harness.run(vec![]);
    harness.click("Add point");
    assert_eq!(bends(&harness), [(0, 0), (120, 0), (480, 1024)]);
    assert_eq!(lane_cursor(&harness), Some(1));
    harness.run(vec![]);
    harness.click("Delete point");
    assert_eq!(bends(&harness), [(0, 0), (480, 1024)]);
    harness.run(vec![]);
    harness.click("Previous point");
    assert_eq!(lane_cursor(&harness), Some(0));
}

#[test]
fn focus_taken_by_the_roll_mid_hold_ends_the_lanes_hold() {
    let mut harness = lane_harness(&[bend(0, 0)]);
    focus_lane(&mut harness);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run_holding(vec![plain(egui::Key::ArrowUp)]);
    let roll = harness.app.roll.widget_id.unwrap();
    harness.action(roll.accesskit_id(), accesskit::Action::Focus, None);
    harness.run_holding(vec![repeat(egui::Key::ArrowUp)]);
    harness.run(vec![release(egui::Key::ArrowUp)]);
    assert_eq!(bends(&harness), [(0, 128)], "the repeat was not the lane's");
    harness.run(vec![press(UNDO, CONTROL)]);
    assert_eq!(bends(&harness), [(0, 0)]);
}

/// A note and a lane point, each its editor's cursor, with the roll focused.
fn both_cursors_set() -> Harness {
    let mut harness = lane_harness(&[bend(480, 0)]);
    focus_lane(&mut harness);
    harness.key(plain(egui::Key::ArrowRight));
    assert_eq!(lane_cursor(&harness), Some(0));
    harness.focus_roll();
    harness.key(plain(egui::Key::ArrowRight));
    assert_eq!(harness.cursor(), Some(0));
    harness
}

fn first_pitch(harness: &Harness) -> u8 {
    harness.notes(0)[0].pitch
}

#[test]
fn a_hold_carried_by_a_click_from_the_roll_to_the_lane_is_two_undo_entries() {
    let mut harness = both_cursors_set();
    harness.run_holding(vec![plain(egui::Key::ArrowUp)]);
    assert_eq!(first_pitch(&harness), 61, "the held Up transposes the note");
    let point = bend_on_screen(&harness, 480, 0);
    click_at(&mut harness, point);
    assert!(lane_focused(&harness), "the click moved focus to the lane");
    harness.run_holding(vec![repeat(egui::Key::ArrowUp)]);
    harness.run(vec![release(egui::Key::ArrowUp)]);
    assert_eq!(bends(&harness), [(480, 128)], "the repeat raised the point");
    harness.run(vec![press(UNDO, CONTROL)]);
    assert_eq!(
        bends(&harness),
        [(480, 0)],
        "one undo takes back the lane's change"
    );
    assert_eq!(first_pitch(&harness), 61, "and only the lane's");
    harness.run(vec![press(UNDO, CONTROL)]);
    assert_eq!(first_pitch(&harness), 60, "a second takes back the roll's");
    assert_eq!(bends(&harness), [(480, 0)]);
}

#[test]
fn a_hold_carried_from_the_lane_to_the_roll_is_two_undo_entries() {
    let mut harness = both_cursors_set();
    focus_lane(&mut harness);
    harness.run_holding(vec![plain(egui::Key::ArrowUp)]);
    assert_eq!(
        bends(&harness),
        [(480, 128)],
        "the held Up raises the point"
    );
    let roll = harness.app.roll.widget_id.unwrap();
    harness.action(roll.accesskit_id(), accesskit::Action::Focus, None);
    assert!(harness.roll_focused());
    harness.run_holding(vec![repeat(egui::Key::ArrowUp)]);
    harness.run(vec![release(egui::Key::ArrowUp)]);
    assert_eq!(first_pitch(&harness), 61, "the repeat transposed the note");
    harness.run(vec![press(UNDO, CONTROL)]);
    assert_eq!(
        first_pitch(&harness),
        60,
        "one undo takes back the roll's change"
    );
    assert_eq!(bends(&harness), [(480, 128)], "and only the roll's");
    harness.run(vec![press(UNDO, CONTROL)]);
    assert_eq!(
        bends(&harness),
        [(480, 0)],
        "a second takes back the lane's"
    );
    assert_eq!(first_pitch(&harness), 60);
}

#[test]
fn a_mixer_lanes_first_point_takes_the_channels_value() {
    let mut project = project_with(&[&[note_at(60, 0, 480)]]);
    project.instruments[0].gain = 0.6;
    let mut harness = shown(project);
    choose(&mut harness, LaneKind::Mixer(MixerParameter::Gain));
    focus_lane(&mut harness);
    harness.key(plain(egui::Key::Enter));
    let events = &harness.app.project.tracks[0].mixer_automation;
    assert_eq!(events.len(), 1);
    assert_eq!((events[0].tick, events[0].value), (0, 0.6));
    assert!(
        lane_name(&harness).starts_with("Mixer automation lane, Channel gain, point 1 of 1"),
        "{}",
        lane_name(&harness)
    );
}

#[test]
fn a_lane_key_in_the_frame_a_redo_removes_its_insert_writes_no_orphan_event() {
    use evil_synth::{Bitcrush, InsertEffect};

    let bits = MixerParameter::Insert {
        slot: 0,
        parameter: evil_project::EffectParameter::BitcrushBits,
    };
    let mut project = project_with(&[&[note_at(60, 0, 480)]]);
    project.instruments[0]
        .inserts
        .push(InsertEffect::Bitcrush(Bitcrush::default()));
    let mut harness = shown(project);
    choose(&mut harness, LaneKind::Mixer(bits));
    focus_lane(&mut harness);
    let with_the_insert = harness.app.project.clone();
    harness.app.project.instruments[0].inserts.clear();
    let selection = harness.app.editor_selection();
    harness.app.history.record(with_the_insert, selection, None);
    harness.run(vec![press(UNDO, CONTROL)]);
    assert_eq!(harness.app.project.instruments[0].inserts.len(), 1);
    focus_lane(&mut harness);
    harness.run(vec![press(egui::Key::Y, CONTROL), plain(egui::Key::Enter)]);
    let mut heard = harness.announcements();
    harness.run(vec![]);
    heard.extend(harness.announcements());
    assert!(harness.app.project.instruments[0].inserts.is_empty());
    assert_eq!(
        harness.app.status, "Channel gain automation edited",
        "the status names the lane the key edited, not the parameter last chosen"
    );
    assert!(
        harness.app.project.tracks[0]
            .mixer_automation
            .iter()
            .all(|event| event.parameter != bits),
        "{:?}",
        harness.app.project.tracks[0].mixer_automation
    );
    harness.run(vec![]);
    heard.extend(harness.announcements());
    assert!(
        lane_name(&harness).contains("Channel gain"),
        "{}",
        lane_name(&harness)
    );
    // What the key is heard as: its outcome, then the focused lane's name, read after it.
    let spoken = harness
        .focused()
        .and_then(|widget| harness.node_of(widget))
        .and_then(|node| node.label().map(str::to_owned))
        .unwrap_or_default();
    assert!(
        spoken.starts_with("Mixer automation lane, Channel gain, point 1 of 1"),
        "{spoken}"
    );
    assert!(heard.contains(&"Added.".to_owned()), "{heard:?}");
    assert!(heard.iter().all(|said| !said.contains("Bits")), "{heard:?}");
}

#[test]
fn every_lane_kinds_controls_are_named() {
    let mut harness = lane_harness(&[bend(0, 0)]);
    for lane in [
        LaneKind::PitchBend,
        LaneKind::ChannelAftertouch,
        LaneKind::PolyAftertouch { note: 60 },
        LaneKind::Controller { number: 1 },
        LaneKind::Mixer(MixerParameter::Gain),
    ] {
        choose(&mut harness, lane);
        focus_lane(&mut harness);
        harness.run(vec![plain(egui::Key::Enter)]);
        harness.run(vec![]);
        let unnamed: Vec<_> = harness
            .nodes()
            .into_iter()
            .filter(|node| {
                node.supports_action(accesskit::Action::Focus)
                    || node.role() == accesskit::Role::ScrollBar
            })
            .filter(|node| node.label().is_none_or(str::is_empty) && node.labelled_by().is_empty())
            .map(|node| format!("{:?} with value {:?}", node.role(), node.value()))
            .collect();
        assert_eq!(unnamed, Vec::<String>::new(), "{lane:?}");
        assert_eq!(
            harness
                .node("Automation panel height, dragged with a pointer")
                .1
                .role(),
            accesskit::Role::Splitter,
            "{lane:?}"
        );
    }
}

#[test]
#[ignore = "a timing: cargo test --release -p midi-evil --lib -- --ignored --nocapture held_key"]
fn a_held_key_on_a_lane_of_twenty_thousand_points_is_timed() {
    let points: Vec<_> = (0..20_000).map(|index| bend(index * 120, 0)).collect();
    let mut harness = lane_harness(&points);
    focus_lane(&mut harness);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run_holding(vec![plain(egui::Key::ArrowRight)]);
    let repeats = 20;
    let started = std::time::Instant::now();
    for _ in 0..repeats {
        harness.run_holding(vec![repeat(egui::Key::ArrowRight)]);
    }
    let per_frame = started.elapsed() / repeats;
    harness.run_holding(vec![plain(egui::Key::ArrowUp)]);
    let started = std::time::Instant::now();
    for _ in 0..repeats {
        harness.run_holding(vec![repeat(egui::Key::ArrowUp)]);
    }
    let per_nudge = started.elapsed() / repeats;
    println!("one held-key frame on 20,000 points: move {per_frame:?}, nudge {per_nudge:?}");
    assert_eq!(lane_cursor(&harness), Some(21));
}

#[test]
fn ramp_to_next_says_why_it_is_refused_and_ramps_from_the_cursor() {
    let mut project = project_with(&[&[note_at(60, 0, 480)]]);
    project.tracks[0].controllers = vec![
        evil_project::ControllerEvent {
            tick: 0,
            controller: 1,
            value: 0,
        },
        evil_project::ControllerEvent {
            tick: 480,
            controller: 1,
            value: 100,
        },
    ];
    let mut harness = shown(project);
    choose(&mut harness, LaneKind::Controller { number: 1 });
    assert!(!harness.enabled("Ramp to next"));
    assert_eq!(
        harness.node("Ramp to next").1.description(),
        Some("Select a point first.")
    );
    focus_lane(&mut harness);
    harness.key(plain(egui::Key::End));
    assert_eq!(
        harness.node("Ramp to next").1.description(),
        Some("No later point far enough away to ramp to.")
    );
    harness.key(plain(egui::Key::Home));
    harness.click("Ramp to next");
    assert_eq!(harness.app.project.tracks[0].controllers.len(), 5);
    assert!(
        harness
            .announcements()
            .contains(&"Ramped with 3 points.".to_owned()),
        "{:?}",
        harness.announcements()
    );
    assert_eq!(lane_cursor(&harness), Some(0));
    harness.run(vec![press(UNDO, CONTROL)]);
    assert_eq!(harness.app.project.tracks[0].controllers.len(), 2);
}

/// The Automation toggle in the Notes view, as opposed to the side panel's Automation button.
fn automation_toggle(harness: &Harness) -> accesskit::NodeId {
    harness
        .output
        .platform_output
        .accesskit_update
        .iter()
        .flat_map(|update| update.nodes.iter())
        .find(|(_, node)| node.label() == Some("Automation") && node.toggled().is_some())
        .map(|(id, _)| *id)
        .expect("the Notes view's Automation toggle")
}

#[test]
fn a_lane_hidden_by_a_toggle_that_moved_no_focus_takes_no_key_in_the_next_frame() {
    let mut harness = lane_harness(&[bend(0, 0), bend(480, 1024)]);
    focus_lane(&mut harness);
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    assert_eq!(lane_cursor(&harness), Some(0));
    let toggle = automation_toggle(&harness);
    harness.action(toggle, accesskit::Action::Click, None);
    assert!(!harness.app.show_automation, "the click hid the panel");
    assert!(
        !harness.app.lane_shown(),
        "the lane is gone from the frame the click was in"
    );
    harness.run(vec![plain(DELETE)]);
    assert_eq!(
        bends(&harness),
        [(0, 0), (480, 1024)],
        "a lane not on screen deletes nothing"
    );
    assert_eq!(
        harness.notes(0),
        &[note_at(60, 0, 480), note_at(62, 480, 480)],
        "and the key goes where it would with no lane: no editor is focused, so nothing takes it"
    );
    assert!(!harness.app.history.can_undo(), "nothing was recorded");
}

#[test]
fn undo_brings_the_restored_lane_cursor_back_into_view() {
    let far = 480 * 256;
    let mut harness = lane_harness(&[bend(0, 0), bend(far, 1024)]);
    // A scroll is animated over a few frames; the check waits for it to come to rest.
    let visible_at_rest = |harness: &mut Harness| {
        for _ in 0..6 {
            harness.run(vec![]);
        }
        let x = bend_on_screen(harness, far, 1024).x;
        (0.0..harness.width).contains(&x)
    };
    focus_lane(&mut harness);
    harness.key(plain(egui::Key::End));
    assert_eq!(lane_cursor(&harness), Some(1));
    assert!(
        visible_at_rest(&mut harness),
        "a move brings its point into view"
    );
    harness.key(plain(egui::Key::ArrowUp));
    harness.key(plain(egui::Key::Home));
    assert_eq!(lane_cursor(&harness), Some(0));
    assert!(
        !visible_at_rest(&mut harness),
        "the far point is out of view at the start"
    );
    harness.key(press(UNDO, CONTROL));
    assert_eq!(bends(&harness), [(0, 0), (far, 1024)]);
    assert_eq!(lane_cursor(&harness), Some(1), "undo restores the cursor");
    assert!(
        visible_at_rest(&mut harness),
        "and brings its point back into view"
    );
}

#[test]
fn ramp_to_next_on_a_shared_pattern_says_how_many_parts_it_changed() {
    let mut project = project_with(&[&[]]);
    let pattern = project
        .add_pattern(evil_project::Pattern {
            notes: vec![note_at(60, 0, 480)],
            controllers: vec![
                evil_project::ControllerEvent {
                    tick: 0,
                    controller: 1,
                    value: 0,
                },
                evil_project::ControllerEvent {
                    tick: 480,
                    controller: 1,
                    value: 100,
                },
            ],
            ..evil_project::Pattern::default()
        })
        .unwrap();
    for start_tick in [0, 1_920] {
        project
            .add_part(
                0,
                evil_project::Part {
                    pattern,
                    start_tick,
                    length_ticks: 1_920,
                },
            )
            .unwrap();
    }
    let mut harness = Harness::new(project);
    harness.app.roll.select_part(0, Some(0));
    harness.app.show_automation = true;
    harness.run(vec![]);
    harness.run(vec![]);
    choose(&mut harness, LaneKind::Controller { number: 1 });
    focus_lane(&mut harness);
    harness.key(plain(egui::Key::Home));
    harness.click("Ramp to next");
    assert_eq!(harness.app.project.patterns[pattern].controllers.len(), 5);
    assert!(
        harness
            .announcements()
            .contains(&"Ramped with 3 points in 2 parts.".to_owned()),
        "{:?}",
        harness.announcements()
    );
}

#[test]
fn f6_from_the_roll_lands_on_the_lane_in_the_automation_panel_and_shift_f6_returns() {
    let mut harness = lane_harness(&[bend(0, 0)]);
    harness.focus_roll();
    harness.key(plain(egui::Key::F6));
    assert!(
        lane_focused(&harness),
        "the Automation panel's stop is the lane"
    );
    assert_eq!(focused_region(&harness), Some(Region::Automation));
    assert_eq!(Region::Automation.name(), "Automation panel");
    let (group, _) = harness.node("Automation panel");
    let (lane, _) = lane_node(&harness);
    let mut inside = vec![group];
    let mut found = false;
    while let Some(parent) = inside.pop() {
        found |= parent == lane;
        let node = harness
            .output
            .platform_output
            .accesskit_update
            .iter()
            .flat_map(|update| update.nodes.iter())
            .find(|(id, _)| *id == parent)
            .map(|(_, node)| node.clone());
        inside.extend(node.into_iter().flat_map(|node| node.children().to_vec()));
    }
    assert!(found, "the lane is inside the Automation panel's group");
    harness.key(press(egui::Key::F6, egui::Modifiers::SHIFT));
    assert!(harness.roll_focused(), "Shift+F6 returns to the roll");
    harness.key(plain(egui::Key::F6));
    harness.key(plain(egui::Key::F6));
    assert_eq!(
        focused_region(&harness),
        Some(Region::Toolbar),
        "after the last region, the first"
    );
}

#[test]
fn with_the_panel_hidden_f6_from_the_roll_goes_to_the_toolbar() {
    let mut harness = Harness::new(project_with(&[&[note_at(60, 0, 480)]]));
    assert!(!harness.app.show_automation);
    harness.focus_roll();
    harness.key(plain(egui::Key::F6));
    assert_eq!(focused_region(&harness), Some(Region::Toolbar));
}

/// The native gate's lane rows (`native-gate.sh`, L-1 to L-6), key for key on the fixture each
/// opens, with the names and announcements each row waits for: what the probe will hear is what
/// the application gives.
mod the_gates_lane_rows {
    use super::*;

    /// Chooses an item of a list by its name, as AT-SPI presses it: the list closes with the
    /// choice, and the focus is back on the combo box that opened it.
    fn choose_in(harness: &mut Harness, list: &str, item: &str) {
        harness.click(list);
        harness.run(vec![]);
        harness.click(item);
        assert!(
            !egui::Popup::is_any_open(&harness.context),
            "{list} stayed open"
        );
        expect(harness, list);
    }

    /// The fixture, the Notes view and its Automation panel, as the side panel's Automation
    /// button leaves them.
    fn fixture(name: &str) -> Harness {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../coordination/web/probes/fixtures")
            .join(format!("{name}.evil"));
        let project = Project::from_json(&std::fs::read_to_string(path).unwrap()).unwrap();
        shown(project)
    }

    fn focused_name(harness: &Harness) -> String {
        harness
            .focused()
            .and_then(|widget| harness.node_of(widget))
            .and_then(|node| node.label().map(str::to_owned))
            .unwrap_or_default()
    }

    /// The row's reach: F6 to the roll, then one F6 more, to the Automation panel, whose stop
    /// is the lane.
    fn reach_lane(harness: &mut Harness, name: &str) {
        if !harness.roll_focused() {
            for region in ["Toolbar", "Side panel"] {
                key(harness, plain(egui::Key::F6));
                assert!(!harness.roll_focused(), "{region} first");
            }
            key(harness, plain(egui::Key::F6));
            assert!(harness.roll_focused(), "the third F6 reaches the roll");
        }
        key(harness, plain(egui::Key::F6));
        expect(harness, name);
        assert_eq!(focused_region(harness), Some(Region::Automation));
    }

    /// One key, then its frame and the frames its name waits for, as the probe's half second
    /// does; returns what was announced on the way.
    fn key(harness: &mut Harness, event: egui::Event) -> Vec<String> {
        harness.run(vec![event]);
        let mut heard = harness.announcements();
        for _ in 0..3 {
            harness.run(vec![]);
            heard.extend(harness.announcements());
        }
        heard
    }

    fn expect(harness: &Harness, text: &str) {
        let name = focused_name(harness);
        assert!(name.contains(text), "{name:?} lacks {text:?}");
    }

    fn heard(said: &[String], text: &str) {
        assert!(
            said.iter().any(|said| said.contains(text)),
            "{said:?} lacks {text:?}"
        );
    }

    fn shift(key: egui::Key) -> egui::Event {
        press(key, egui::Modifiers::SHIFT)
    }

    const LANE: &str = "Automation lane, Pitch bend";

    #[test]
    fn l_1_right_end_and_home_and_their_edges() {
        let mut harness = fixture("lanes");
        reach_lane(&mut harness, LANE);
        expect(&harness, "Automation lane, Pitch bend, 3 points");
        assert!(
            lane_node(&harness)
                .1
                .description()
                .is_some_and(|description| description.contains("Tab leaves the lane"))
        );
        key(&mut harness, plain(egui::Key::ArrowRight));
        expect(
            &harness,
            "Automation lane, Pitch bend, point 1 of 3, bar 1 beat 1, bend 0",
        );
        key(&mut harness, plain(egui::Key::End));
        expect(&harness, "point 3 of 3, bar 1 beat 3, bend -1024");
        let name = focused_name(&harness);
        heard(
            &key(&mut harness, plain(egui::Key::End)),
            "Nothing after this one.",
        );
        assert_eq!(focused_name(&harness), name);
        key(&mut harness, plain(egui::Key::Home));
        expect(&harness, "point 1 of 3, bar 1 beat 1, bend 0");
        heard(
            &key(&mut harness, plain(egui::Key::Home)),
            "Nothing before this one.",
        );
    }

    #[test]
    fn l_2_values_time_and_add_with_their_edges() {
        let mut harness = fixture("lanes");
        reach_lane(&mut harness, LANE);
        key(&mut harness, plain(egui::Key::ArrowRight));
        key(&mut harness, plain(egui::Key::ArrowUp));
        expect(&harness, "point 1 of 3, bar 1 beat 1, bend 128");
        key(&mut harness, shift(egui::Key::ArrowUp));
        expect(&harness, "bend 1152");
        key(&mut harness, plain(egui::Key::ArrowDown));
        expect(&harness, "bend 1024");
        heard(
            &key(&mut harness, press(egui::Key::ArrowLeft, CONTROL)),
            "Cannot move earlier.",
        );
        key(&mut harness, press(egui::Key::ArrowRight, CONTROL));
        expect(&harness, "point 1 of 3, bar 1 beat 1.25, bend 1024");
        heard(&key(&mut harness, plain(egui::Key::Enter)), "Added.");
        expect(&harness, "point 2 of 4, bar 1 beat 1.5, bend 1024");
        key(&mut harness, plain(egui::Key::End));
        for _ in 0..7 {
            key(&mut harness, shift(egui::Key::ArrowDown));
        }
        expect(&harness, "point 4 of 4, bar 1 beat 3, bend -8192");
        heard(
            &key(&mut harness, shift(egui::Key::ArrowDown)),
            "Cannot go lower.",
        );
    }

    #[test]
    fn l_3_a_held_right_is_heard_once_at_rest() {
        let mut harness = fixture("lanes");
        reach_lane(&mut harness, LANE);
        key(&mut harness, plain(egui::Key::ArrowRight));
        harness.run_holding(vec![plain(egui::Key::ArrowRight)]);
        let held = focused_name(&harness);
        let mut said = harness.announcements();
        for _ in 0..5 {
            harness.run_holding(vec![repeat(egui::Key::ArrowRight)]);
            assert_eq!(focused_name(&harness), held, "the name rests while held");
            said.extend(harness.announcements());
        }
        said.extend(key(&mut harness, release(egui::Key::ArrowRight)));
        expect(&harness, "point 3 of 3, bar 1 beat 3, bend -1024");
        assert_eq!(
            said.iter()
                .filter(|said| said.contains("Nothing after this one."))
                .count(),
            1,
            "{said:?}"
        );
    }

    #[test]
    fn l_4_delete_undo_escape_and_the_buttons() {
        let mut harness = fixture("lanes");
        reach_lane(&mut harness, LANE);
        key(&mut harness, plain(egui::Key::ArrowRight));
        key(&mut harness, plain(egui::Key::ArrowRight));
        expect(&harness, "point 2 of 3, bar 1 beat 2, bend 1024");
        heard(&key(&mut harness, plain(DELETE)), "Removed.");
        expect(&harness, "point 2 of 2, bar 1 beat 3, bend -1024");
        heard(
            &key(&mut harness, press(UNDO, CONTROL)),
            "Undid the last edit.",
        );
        expect(&harness, "point 2 of 3, bar 1 beat 2, bend 1024");
        heard(
            &key(&mut harness, plain(egui::Key::Escape)),
            "No point selected.",
        );
        expect(&harness, "Automation lane, Pitch bend, 3 points");
        key(&mut harness, plain(egui::Key::Tab));
        expect(&harness, "Previous point");
        heard(
            &key(&mut harness, plain(egui::Key::Space)),
            "Point 3 of 3, bar 1 beat 3, bend -1024",
        );
        expect(&harness, "Previous point");
        key(&mut harness, plain(egui::Key::Tab));
        expect(&harness, "Next point");
        heard(
            &key(&mut harness, plain(egui::Key::Space)),
            "Nothing after this one.",
        );
        expect(&harness, "Next point");
        key(&mut harness, plain(egui::Key::Tab));
        expect(&harness, "Point earlier");
        heard(
            &key(&mut harness, plain(egui::Key::Space)),
            "Point 3 of 3, bar 1 beat 2.75, bend -1024",
        );
        expect(&harness, "Point earlier");
        for _ in 0..3 {
            key(&mut harness, shift(egui::Key::Tab));
        }
        expect(&harness, "Automation lane, Pitch bend, point 3 of 3");
        key(&mut harness, plain(egui::Key::Escape));
        expect(&harness, "Automation lane, Pitch bend, 3 points");
        key(&mut harness, plain(egui::Key::Escape));
        assert!(!focused_name(&harness).contains("Automation lane"));
    }

    #[test]
    fn l_5_the_mixer_lanes_gain_and_a_whole_number_insert_parameter() {
        let mut harness = fixture("lanes");
        choose_in(&mut harness, "Automation lane kind", "Mixer (native)");
        reach_lane(&mut harness, "Mixer automation lane, Channel gain, 1 point");
        key(&mut harness, plain(egui::Key::ArrowRight));
        expect(
            &harness,
            "Mixer automation lane, Channel gain, point 1 of 1, bar 1 beat 1, value 0.5",
        );
        key(&mut harness, plain(egui::Key::ArrowUp));
        expect(&harness, "value 0.51");
        key(&mut harness, shift(egui::Key::ArrowUp));
        expect(&harness, "value 0.61");
        choose_in(
            &mut harness,
            "Mixer parameter",
            "Insert 1 · Bitcrush · Bits",
        );
        reach_lane(
            &mut harness,
            "Mixer automation lane, Insert 1 · Bitcrush · Bits, 1 point",
        );
        key(&mut harness, plain(egui::Key::ArrowRight));
        expect(&harness, "point 1 of 1, bar 1 beat 1, value 8");
        key(&mut harness, plain(egui::Key::ArrowUp));
        expect(&harness, "value 9");
        key(&mut harness, shift(egui::Key::ArrowUp));
        expect(&harness, "value 13");
    }

    #[test]
    fn l_6_r_4_reversed_the_lanes_delete_takes_the_point_and_the_note_stays() {
        let mut harness = fixture("lane-point");
        harness.focus_roll();
        key(&mut harness, plain(egui::Key::ArrowRight));
        expect(&harness, "Piano roll, C 4, bar 1 beat 1");
        reach_lane(&mut harness, LANE);
        expect(&harness, "Automation lane, Pitch bend, 1 point");
        key(&mut harness, plain(egui::Key::ArrowRight));
        expect(
            &harness,
            "Automation lane, Pitch bend, point 1 of 1, bar 1 beat 2, bend 0",
        );
        heard(&key(&mut harness, plain(DELETE)), "Removed.");
        expect(&harness, "Automation lane, Pitch bend, 0 points");
        assert!(
            harness.nodes().iter().any(|node| node
                .label()
                .is_some_and(|name| name.starts_with("Piano roll, C 4, bar 1 beat 1"))),
            "the roll's note and its cursor stay"
        );
        assert_eq!(harness.notes(0).len(), 2);
    }
}

#[test]
fn the_automation_toggle_keeps_the_focus_as_it_shows_and_hides_the_panel() {
    for platform in [
        crate::platform::Platform::Desktop,
        crate::platform::Platform::Browser,
    ] {
        let project = project_with(&[&[note_at(60, 0, 480), note_at(62, 480, 480)]]);
        let mut harness = match platform {
            crate::platform::Platform::Desktop => Harness::new(project),
            crate::platform::Platform::Browser => super::front_end_tests::browser(project),
        };
        harness.app.select_view(View::Notes);
        harness.run(vec![]);
        harness.action(automation_toggle(&harness), accesskit::Action::Focus, None);
        harness.run(vec![]);
        let toggle = harness.focused();
        assert!(toggle.is_some(), "{platform:?}: the toggle takes the focus");
        for shown in [true, false] {
            harness.key(plain(egui::Key::Enter));
            assert_eq!(harness.app.show_automation, shown, "{platform:?}");
            assert_eq!(
                harness.focused(),
                toggle,
                "{platform:?}: the toggle kept the focus as the panel was {}",
                if shown { "shown" } else { "hidden" }
            );
        }
    }
}

#[test]
fn the_side_panels_automation_button_says_it_showed_the_panel() {
    for platform in [
        crate::platform::Platform::Desktop,
        crate::platform::Platform::Browser,
    ] {
        let project = project_with(&[&[note_at(60, 0, 480)]]);
        let mut harness = match platform {
            crate::platform::Platform::Desktop => Harness::new(project),
            crate::platform::Platform::Browser => super::front_end_tests::browser(project),
        };
        harness.run(vec![]);
        let button = harness
            .output
            .platform_output
            .accesskit_update
            .iter()
            .flat_map(|update| update.nodes.iter())
            .find(|(_, node)| node.label() == Some("Automation") && node.toggled().is_none())
            .map(|(id, _)| *id)
            .expect("the side panel draws its Automation button");
        harness.action(button, accesskit::Action::Focus, None);
        let frame = super::front_end_tests::spoken(&mut harness, vec![plain(egui::Key::Enter)]);
        assert!(harness.app.show_automation, "{platform:?}");
        assert_eq!(
            frame.announcement.as_deref(),
            Some(crate::speech::AUTOMATION_PANEL_SHOWN),
            "{platform:?}"
        );
    }
}

#[test]
fn a_lane_too_long_for_its_panel_names_its_scroll_bar_on_both_platforms() {
    for platform in [
        crate::platform::Platform::Desktop,
        crate::platform::Platform::Browser,
    ] {
        let mut project = project_with(&[&[note_at(60, 0, 480)]]);
        project.tracks[0].pitch_bends = (0..400).map(|index| bend(index * 480, 0)).collect();
        let mut harness = match platform {
            crate::platform::Platform::Desktop => Harness::new(project),
            crate::platform::Platform::Browser => super::front_end_tests::browser(project),
        };
        harness.app.select_view(View::Notes);
        harness.app.show_automation = true;
        harness.run(vec![]);
        harness.run(vec![]);
        let bars: Vec<String> = harness
            .nodes()
            .iter()
            .filter_map(|node| node.label().map(str::to_owned))
            .filter(|name| name.contains("scroll bar"))
            .collect();
        assert!(
            bars.iter()
                .any(|name| name == "Automation lane, horizontal scroll bar"),
            "{platform:?}: the scroll bars named are {bars:?}"
        );
    }
}

#[test]
fn every_list_the_lane_controls_open_is_named() {
    let mut harness = lane_harness(&[bend(0, 0)]);
    for (lane, list, menu) in [
        (LaneKind::PitchBend, "Automation lane kind", "Lane kinds"),
        (
            LaneKind::Controller { number: 1 },
            "Controller",
            "Controllers",
        ),
        (
            LaneKind::Controller { number: 1 },
            "Ramp grid",
            "Ramp grids",
        ),
        (
            LaneKind::Mixer(MixerParameter::Gain),
            "Mixer parameter",
            "Mixer parameters",
        ),
    ] {
        choose(&mut harness, lane);
        harness.click(list);
        harness.run(vec![]);
        let unnamed: Vec<_> = harness
            .nodes()
            .into_iter()
            .filter(|node| node.supports_action(accesskit::Action::Focus))
            .filter(|node| node.label().is_none_or(str::is_empty) && node.labelled_by().is_empty())
            .map(|node| format!("{:?}", node.role()))
            .collect();
        assert_eq!(unnamed, Vec::<String>::new(), "{list} open");
        assert_eq!(harness.node(menu).1.role(), accesskit::Role::Menu, "{list}");
        harness.key(plain(egui::Key::Escape));
    }
}

#[test]
fn tab_passes_the_editor_and_the_note_inspector_before_the_automation_panel() {
    use crate::regions::{Region, region_of, tab_order};
    let mut harness = lane_harness(&[bend(0, 0)]);
    harness.focus_roll();
    harness.run(vec![plain(egui::Key::ArrowRight)]);
    harness.run(Vec::new());
    let regions: Vec<Region> = tab_order(&harness.context)
        .into_iter()
        .filter_map(|widget| region_of(&harness.context, widget))
        .collect();
    let mut passed = regions.clone();
    passed.dedup();
    assert_eq!(
        passed,
        Region::ORDER,
        "Tab passes each region once, in the order F6 does"
    );
}

#[test]
fn the_roll_gives_the_automation_panel_its_room_when_it_opens_and_takes_it_back() {
    let mut harness = lane_harness(&[bend(0, 0)]);
    // The panel's handle lies along its top edge.
    let panel_top = |harness: &Harness| {
        let handle = harness
            .node("Automation panel height, dragged with a pointer")
            .1
            .bounds()
            .unwrap();
        ((handle.y0 + handle.y1) / 2.0) as f32
    };
    let visible_bottom = |harness: &Harness| {
        harness
            .context
            .read_response(harness.app.roll.widget_id.unwrap())
            .unwrap()
            .interact_rect
            .bottom()
    };
    // One frame to measure the panel, one to make room, and one because a widget's place is
    // read from the frame before.
    let settle = |harness: &mut Harness| (0..3).for_each(|_| harness.run(Vec::new()));
    settle(&mut harness);
    let beside_the_panel = visible_bottom(&harness);
    assert!(beside_the_panel <= panel_top(&harness));
    harness.app.show_automation = false;
    settle(&mut harness);
    assert!(visible_bottom(&harness) > beside_the_panel);
    harness.app.show_automation = true;
    settle(&mut harness);
    assert_eq!(visible_bottom(&harness), beside_the_panel);
}
