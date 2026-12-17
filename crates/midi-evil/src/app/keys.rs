//! One ordered key dispatch per frame. Each key event goes, in the order it arrived, to the
//! focused editor when that editor takes the chord and to the application's commands when not,
//! and is consumed by whoever handled it. Running the global commands first and the editors
//! after would turn Delete then Control+Z, arriving in one frame, into an undo then a delete.
//! The application's editors are the piano roll, the arranger and the automation lane; the lane
//! is shown only below the roll.

use super::*;
use crate::announcer::Announcer;
use crate::arranger::edits::SongCommand;
use crate::key_help::AppCommand;
use crate::lane::{self, LaneEditor, ShownLane, edits::LaneCommand};
use crate::piano_roll::{
    EditedSequence,
    edits::{Outcome, RollCommand},
};
use crate::regions;
use crate::speech;

impl StudioApp {
    pub(super) fn dispatch_keys(&mut self, context: &egui::Context) {
        let events = context.input(|input| input.events.clone());
        if self.question_holds_the_application() {
            let taken = self.question_keys(context, &events);
            take_from_the_frame(context, &taken);
            return;
        }
        // A menu, a combo box's list or a window owns Escape and the arrows while it is up.
        let behind_a_popup = self.popup_or_window_open(context);
        let mut roll = self.roll.widget_id.filter(|_| {
            self.view() == View::Notes && !self.project.tracks.is_empty() && !behind_a_popup
        });
        let mut song = self.song.widget_id.filter(|_| {
            self.view() == View::Song && !self.project.tracks.is_empty() && !behind_a_popup
        });
        let mut lane = self
            .automation
            .editor
            .widget_id
            .filter(|_| self.lane_shown() && !behind_a_popup);
        // A field whose edit ended keeps its place without egui's focus, and Tab moves on from
        // it: the Tab is taken here, before egui walks from nothing to the first control.
        let tab = events.iter().position(|event| {
            matches!(event, egui::Event::Key { key: egui::Key::Tab, pressed: true, modifiers, .. }
                if modifiers.is_none() || modifiers.shift_only())
        });
        let next_stop_after_the_place_kept = tab.and_then(|position| match events[position] {
            egui::Event::Key { modifiers, .. }
                if context.memory(|memory| memory.focused()).is_none() =>
            {
                self.announcer
                    .next_stop_after_the_place_kept(!modifiers.shift)
            }
            _ => None,
        });
        if let Some(next) = next_stop_after_the_place_kept {
            // egui read the Tab before this frame began; its walk is called off.
            context.memory_mut(|memory| {
                memory.request_focus(next);
                memory.move_focus(egui::FocusDirection::None);
            });
        }
        let mut focused = context.memory(|memory| memory.focused());
        let editor_focused = |focused: Option<egui::Id>, editors: [Option<egui::Id>; 3]| {
            focused.is_some() && editors.contains(&focused)
        };
        self.end_gesture_unless_held_in(
            focused.filter(|_| editor_focused(focused, [roll, song, lane])),
        );
        if roll.is_some() && focused.is_none() && self.roll.had_focus && self.roll_has_cursor() {
            // egui drops focus on Escape before any widget runs; with a cursor, Escape is the
            // roll's, and it clears the cursor instead.
            if let (true, Some(roll)) = (escape_pressed(&events), roll) {
                context.memory_mut(|memory| memory.request_focus(roll));
                focused = Some(roll);
            }
        }
        if let Some(lane) = lane
            && focused.is_none()
            && self.automation.editor.had_focus
            && self.lane_has_cursor()
            && escape_pressed(&events)
        {
            // As for the roll: with a cursor, Escape is the lane's.
            context.memory_mut(|memory| memory.request_focus(lane));
            focused = Some(lane);
        }
        // Only a text field being edited keeps the application's chords from it; a focused
        // editor that does not claim a chord leaves it to the application.
        let text_editing = context.text_edit_focused();
        let platform = crate::platform::of(context);
        let mut handled = vec![false; events.len()];
        let mut last_focus_move_was_an_editors = false;
        for (position, event) in events.iter().enumerate() {
            if self.question_holds_the_application() {
                // A command earlier in this frame asked a question: the rest of the frame's keys
                // are the question's, and nothing behind it hears them.
                let taken = self.question_keys(context, &events[position..]);
                handled[position..].copy_from_slice(&taken);
                break;
            }
            let egui::Event::Key {
                key,
                pressed,
                repeat,
                modifiers,
                ..
            } = *event
            else {
                continue;
            };
            self.announcer.observe_key(key, pressed, repeat);
            // A release moves no focus; only a later press can take the last move from the roll.
            if !pressed {
                self.track_gesture(key, modifiers, false, false, None);
                continue;
            }
            if moves_egui_focus(key, modifiers) {
                last_focus_move_was_an_editors = false;
            }
            let roll_focused = roll.is_some() && focused == roll;
            let song_focused = song.is_some() && focused == song;
            let lane_focused = lane.is_some() && focused == lane;
            let roll_command = RollCommand::from_key(key, modifiers).filter(|_| roll_focused);
            let song_command = SongCommand::from_key(key, modifiers).filter(|_| song_focused);
            let lane_command = LaneCommand::from_key(key, modifiers).filter(|_| lane_focused);
            self.track_gesture(
                key,
                modifiers,
                true,
                repeat,
                // Each editor's command is found only while that editor is focused.
                focused.filter(|_| {
                    roll_command.is_some_and(RollCommand::repeats_when_held)
                        || song_command.is_some_and(SongCommand::repeats_when_held)
                        || lane_command.is_some_and(LaneCommand::repeats_when_held)
                }),
            );
            if key == egui::Key::Tab && (modifiers.is_none() || modifiers.shift_only()) {
                // Taken above, from a kept place: egui must not walk it again.
                if next_stop_after_the_place_kept.is_some() {
                    handled[position] = true;
                    continue;
                }
                // Focus leaves at the end of the frame; nothing after the Tab is the editor's.
                if roll_focused || song_focused || lane_focused {
                    focused = None;
                }
                continue;
            }
            let app_command = AppCommand::from_press(key, modifiers, platform);
            if let Some(region @ (AppCommand::NextRegion | AppCommand::PreviousRegion)) =
                app_command
            {
                let forwards = region == AppCommand::NextRegion;
                if !repeat
                    && !behind_a_popup
                    && let Some(target) = regions::next_stop(context, focused, forwards)
                {
                    context.memory_mut(|memory| memory.request_focus(target));
                    focused = Some(target);
                }
                handled[position] = !behind_a_popup;
                continue;
            }
            if let Some(command) = roll_command {
                // A held key repeats a move or a nudge; a held Delete or Enter would empty the
                // roll or fill it, one repeat at a time.
                if !repeat || command.repeats_when_held() {
                    self.roll_key(command);
                    last_focus_move_was_an_editors |= moves_egui_focus(key, modifiers);
                }
                handled[position] = true;
                continue;
            }
            if let Some(command) = lane_command {
                // As the roll's: a held Delete or Enter would empty the lane or fill it.
                if !repeat || command.repeats_when_held() {
                    self.lane_key(command);
                    last_focus_move_was_an_editors |= moves_egui_focus(key, modifiers);
                }
                handled[position] = true;
                continue;
            }
            if let Some(command) = song_command {
                // A held key repeats a move or a nudge; a held Delete would empty the track.
                if (!repeat || command.repeats_when_held()) && self.song_key(command) {
                    // Opened in the roll: nothing after it in this frame is the arranger's.
                    song = None;
                }
                last_focus_move_was_an_editors |= moves_egui_focus(key, modifiers);
                handled[position] = true;
                continue;
            }
            if !repeat {
                // Space is the transport's unless the focused widget acts on Space itself: a
                // button or a checkbox does; the application's own editors do not.
                let space_is_free = focused.is_none_or(|widget| {
                    roll_focused
                        || song_focused
                        || lane_focused
                        || crate::custom_editors::was_registered(context, widget)
                });
                let showing =
                    piano_roll::sequence_context(&self.project, &self.roll, self.document);
                let view = self.view();
                handled[position] = app_command.is_some_and(|command| {
                    self.command_key(command, platform, text_editing, space_is_free)
                });
                // An undo, a redo or a replaced document may take away what the roll showed;
                // nothing after it in this frame is the roll's unless it shows the same notes.
                let still_showing =
                    piano_roll::sequence_context(&self.project, &self.roll, self.document);
                if handled[position]
                    && (still_showing != showing
                        || self.view() != view
                        || self.project.tracks.is_empty())
                {
                    // The lane is the roll's sequence's: it goes with it.
                    roll = None;
                    lane = None;
                }
                if handled[position] && (self.view() != view || self.project.tracks.is_empty()) {
                    song = None;
                }
                if handled[position] {
                    focused = context.memory(|memory| memory.focused());
                }
            }
        }
        take_from_the_frame(context, &handled);
        if last_focus_move_was_an_editors {
            // egui chose a direction to move focus from this frame's keys before the editor
            // could claim them; on the frame focus arrives its focus-lock filter is not in force.
            context.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        }
    }

    /// A menu or a combo box's list (both kept open in egui's memory), or one of the
    /// application's windows.
    pub(super) fn popup_or_window_open(&self, context: &egui::Context) -> bool {
        egui::Popup::is_any_open(context)
            || self.show_about
            || self.sounds.open
            || self.recovery.open
            || self.show_key_help
    }

    fn roll_has_cursor(&self) -> bool {
        let context = piano_roll::sequence_context(&self.project, &self.roll, self.document);
        self.roll.cursor.index(context).is_some()
    }

    fn lane_has_cursor(&self) -> bool {
        let context = piano_roll::sequence_context(&self.project, &self.roll, self.document);
        automation::lane_context(&self.project, context, &self.automation)
            .is_some_and(|lane| self.automation.editor.cursor.index(lane).is_some())
    }

    /// The lane the panel showed last frame and still shows, over the sequence the roll shows now, with its
    /// editor and the announcer: borrowed apart, so one call can edit the lane and speak.
    pub(super) fn shown_lane(
        &mut self,
    ) -> Option<(ShownLane<'_>, &mut LaneEditor, &mut Announcer)> {
        if !self.lane_shown() {
            return None;
        }
        let context = piano_roll::sequence_context(&self.project, &self.roll, self.document);
        let shown = automation::shown_lane(&mut self.project, context, &self.automation)?;
        Some((shown, &mut self.automation.editor, &mut self.announcer))
    }

    /// One lane command, recorded at the key as a roll key's is.
    fn lane_key(&mut self, command: LaneCommand) {
        if command == LaneCommand::ReadTransport {
            self.announcer
                .announce(speech::describe_transport(&self.transport_state()));
            return;
        }
        self.record_pending_edit();
        let before = self.editor_snapshot();
        let Some((mut shown, editor, announcer)) = self.shown_lane() else {
            return;
        };
        let (result, points) = lane::run_command(&mut shown, editor, command, announcer);
        let name = shown.name(&points, editor);
        let outcome = speech::describe_lane_outcome(result.outcome, shown.edited.origin);
        let (lane, automates) = (shown.context.lane, shown.automates.clone());
        drop(shown);
        // An edit says what was edited, as the pointer's does; anything else, where the cursor is.
        let wrote = matches!(
            result.outcome,
            Outcome::Edited | Outcome::Added | Outcome::Deleted { .. }
        );
        let context = piano_roll::sequence_context(&self.project, &self.roll, self.document);
        self.status = match (wrote, outcome) {
            (true, _) => piano_roll::sequence_mut(&mut self.project, context)
                .map(|sequence| automation::edit_status(lane, &automates, sequence))
                .unwrap_or(name),
            (false, Some(outcome)) => format!("{outcome} {name}"),
            (false, None) => name,
        };
        self.record_key_edit(before);
    }

    fn roll_key(&mut self, command: RollCommand) {
        if command == RollCommand::ReadTransport {
            self.announcer
                .announce(speech::describe_transport(&self.transport_state()));
            return;
        }
        // What the frame changed before this key is an entry of its own; this key's change is
        // recorded here, at the key, under its gesture, and the frame's end sees only what the
        // rest of the frame changes.
        self.record_pending_edit();
        let before = self.editor_snapshot();
        let context = piano_roll::sequence_context(&self.project, &self.roll, self.document);
        let edited = EditedSequence::new(&self.project, context);
        let Some(sequence) = piano_roll::sequence_mut(&mut self.project, context) else {
            return;
        };
        let result = piano_roll::run_command(
            sequence,
            &mut self.roll,
            &edited,
            command,
            &mut self.announcer,
        );
        if matches!(
            result.outcome,
            Outcome::Edited | Outcome::Added | Outcome::Deleted { .. }
        ) {
            self.dirty = true;
        }
        let name = edited.roll_name(sequence.notes(), &self.roll);
        self.status = match speech::describe_outcome(result.outcome, edited.origin) {
            Some(outcome) => format!("{outcome} {name}"),
            None => name,
        };
        self.record_key_edit(before);
    }

    /// The application's own chords, on a key's first press. Returns whether the key was taken.
    fn command_key(
        &mut self,
        command: AppCommand,
        platform: crate::platform::Platform,
        text_editing: bool,
        space_is_free: bool,
    ) -> bool {
        match command {
            AppCommand::NewProject => self.new_project(),
            AppCommand::OpenProject => self.open_project(),
            AppCommand::SaveProject if self.view() == View::Pads => self.save_beats_bank(),
            AppCommand::SaveProject => self.save_project(),
            // A text field being edited keeps its own undo, and its own Space and arrows.
            AppCommand::Undo | AppCommand::Redo if text_editing => return false,
            AppCommand::Undo => self.undo(),
            AppCommand::Redo => self.redo(),
            _ if text_editing => return false,
            AppCommand::PreviousSound | AppCommand::NextSound if self.show_about => return false,
            AppCommand::PreviousSound => self.cycle_sound(true),
            AppCommand::NextSound => self.cycle_sound(false),
            AppCommand::PlayOrStop if !space_is_free => return false,
            AppCommand::PlayOrStop => {
                if self.play_cancels_the_workers_work() {
                    self.cancel_the_workers_work();
                } else if self.queued_render.is_some() {
                    self.stop_transport();
                } else if self.render_is_cancelling() {
                    self.play(platform);
                } else if self.preview.is_some()
                    || self.render_job.is_some()
                    || self.recorder.is_some()
                {
                    // A take with no preview is still the transport running.
                    self.stop_transport();
                } else {
                    self.play(platform);
                }
            }
            AppCommand::NextRegion | AppCommand::PreviousRegion => return false,
        }
        true
    }
}

/// Takes from the frame's input each event whose place in `taken` is true, so no widget sees it.
fn take_from_the_frame(context: &egui::Context, taken: &[bool]) {
    context.input_mut(|input| {
        let mut position = 0;
        input.events.retain(|_| {
            let keep = !taken.get(position).copied().unwrap_or(false);
            position += 1;
            keep
        });
    });
}

/// Whether the frame holds a first press of Escape.
fn escape_pressed(events: &[egui::Event]) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            egui::Event::Key {
                key: egui::Key::Escape,
                pressed: true,
                repeat: false,
                ..
            }
        )
    })
}

/// The keys egui itself moves focus with, when no focus-lock filter holds them.
fn moves_egui_focus(key: egui::Key, modifiers: egui::Modifiers) -> bool {
    use egui::Key;
    match key {
        Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight => modifiers.is_none(),
        Key::Tab => modifiers.is_none() || modifiers.shift_only(),
        _ => false,
    }
}
