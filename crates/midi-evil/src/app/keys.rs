//! One ordered key dispatch per frame. Each key event goes, in the order it arrived, to the
//! focused editor when that editor takes the chord and to the application's commands when not,
//! and is consumed by whoever handled it. Running the global commands first and the editors
//! after would turn Delete then Control+Z, arriving in one frame, into an undo then a delete.
//! The application's editors are the piano roll, the arranger, the automation lane and the pads;
//! the lane is shown only below the roll.

use super::bars::HeldEscape;
use super::*;
use crate::announcer::Announcer;
use crate::arranger::edits::SongCommand;
use crate::beats::cursor::PadCommand;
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
        self.frame_began_behind_a_popup = self.popup_or_window_open(context);
        let events = context.input(|input| input.events.clone());
        if !self.carried_input.is_empty() {
            // The input this frame's input was cut short of waits for the next frame.
            context.request_repaint();
        }
        if self.question_holds_the_application() {
            let taken = self.question_keys(context, &events);
            take_from_the_frame(context, &taken);
            return;
        }
        if events.iter().any(is_parameter_key)
            && context
                .memory(|memory| memory.focused())
                .is_some_and(|widget| crate::custom_editors::was_parameter(context, widget))
        {
            // The control's arrows are its own from its first frame, before it has told egui so:
            // a control Tab reached in the frame before would otherwise lose focus to an arrow.
            context.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        }
        // A menu, a combo box's list or a window owns Escape and the arrows while it is up.
        let behind_a_popup = self.popup_or_window_open(context);
        // Then the panel the focus is in, or was before egui took the Escape as its end.
        let mut events = events;
        let mut taken = self.held_escape_repeats(context, &events);
        let is_the_panels =
            self.side_panel_has_the_escape && !behind_a_popup && escape_pressed(&events);
        if self.side_panel_is_typed_in && escape_pressed(&events) {
            self.escape_held = Some(HeldEscape { focus: None });
        }
        if is_the_panels {
            self.escape_held = Some(HeldEscape {
                focus: self.side_panel_button,
            });
            self.close_the_side_panel(context);
            for (event, taken) in events.iter().zip(&mut taken) {
                *taken |= escape_pressed(std::slice::from_ref(event));
            }
        }
        if taken.contains(&true) {
            take_from_the_frame(context, &taken);
            events = context.input(|input| input.events.clone());
        }
        let events = events;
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
        let mut pads = self
            .beats
            .widget_id
            .filter(|_| self.view() == View::Pads && !behind_a_popup);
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
        let editor_focused = |focused: Option<egui::Id>, editors: [Option<egui::Id>; 4]| {
            focused.is_some() && editors.contains(&focused)
        };
        let parameter_focused = |focused: Option<egui::Id>| {
            focused.is_some_and(|widget| crate::custom_editors::was_parameter(context, widget))
        };
        self.end_gesture_unless_held_in(focused.filter(|_| {
            editor_focused(focused, [roll, song, lane, pads]) || parameter_focused(focused)
        }));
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
            let pads_focused = pads.is_some() && focused == pads;
            let roll_command = RollCommand::from_key(key, modifiers).filter(|_| roll_focused);
            let song_command = SongCommand::from_key(key, modifiers).filter(|_| song_focused);
            let lane_command = LaneCommand::from_key(key, modifiers).filter(|_| lane_focused);
            let pad_command = PadCommand::from_key(key, modifiers).filter(|_| pads_focused);
            let parameter_command = crate::controls::parameter_key(key, modifiers)
                .filter(|_| parameter_focused(focused));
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
                        || parameter_command.is_some()
                }),
            );
            if key == egui::Key::Tab && (modifiers.is_none() || modifiers.shift_only()) {
                // Taken above, from a kept place: egui must not walk it again.
                if next_stop_after_the_place_kept.is_some() {
                    handled[position] = true;
                    continue;
                }
                // Focus leaves at the end of the frame; nothing after the Tab is the editor's.
                if roll_focused || song_focused || lane_focused || pads_focused {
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
            if let Some(command) = pad_command {
                if !repeat || command.repeats_when_held() {
                    self.beats.cursor_key(command, &mut self.announcer);
                    self.status = self.beats.pad_under_the_cursor();
                    last_focus_move_was_an_editors |= moves_egui_focus(key, modifiers);
                }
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
                        || pads_focused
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
                if handled[position] && self.view() != view {
                    pads = None;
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

    /// Puts the input the last frame carried in front of this frame's own; then ends the frame
    /// where a rule below says, carrying the rest, untouched and in order, to the next frame,
    /// where the ordinary dispatch meets it. It is done before egui reads the input, so nothing
    /// it carries is read twice.
    ///
    /// A frame ends after a key that moves the focus — Tab, Shift+Tab or a region chord —
    /// since egui moves the focus only once a frame is over: a key after it is then the control
    /// the focus moved to, as it would be were the keys pressed slower.
    ///
    /// And a focused dial or fader takes its keys while it is drawn, after the key dispatch has
    /// run every other key of the frame. So where its keys and any other input meet in one
    /// frame, the frame ends there: an Undo after an Up then undoes the Up, and a typed field
    /// keeps its own Undo. A key let go in the frame that also holds its press or its last
    /// repeat is let go in the next, so that repeat is drawn as part of the hold; and what
    /// follows a release waits too, so two taps are two edits.
    ///
    /// Beside an open side panel every Escape ends the frame too: one ends the edit of a field,
    /// the next closes the panel, and the one after that is the instrument's.
    pub(super) fn take_up_carried_input(
        &mut self,
        context: &egui::Context,
        raw_input: &mut egui::RawInput,
    ) {
        // While the window is hidden no pass is run, and the input this last let through comes
        // again, ahead of what is new: what was carried belongs behind it.
        let pass = context.cumulative_pass_nr();
        let (last_pass, let_through) = std::mem::replace(&mut self.input_let_through, (pass, 0));
        let kept = if pass == last_pass {
            let_through.min(raw_input.events.len())
        } else {
            0
        };
        let carried = std::mem::take(&mut self.carried_input);
        raw_input.events.splice(kept..kept, carried);
        if std::mem::take(&mut self.focus_was_moved_back) && pass != last_pass {
            // egui moves the focus back only as this frame begins, and a field readies its text
            // for typing over in the frame it gains the focus: this frame takes no input.
            self.carried_input = std::mem::take(&mut raw_input.events);
            return;
        }
        let events = &raw_input.events;
        let platform = crate::platform::of(context);
        let after_a_focus_move = events
            .iter()
            .position(|event| moves_the_focus(event, platform))
            .map(|position| position + 1);
        let parameter_focused = context
            .memory(|memory| memory.focused())
            .is_some_and(|widget| crate::custom_editors::was_parameter(context, widget));
        let where_the_controls_keys_meet_other_input =
            events.first().filter(|_| parameter_focused).and_then(|_| {
                // What does nothing of itself — the pointer passing over, a key let go — cuts
                // no frame, or a moving pointer beside a held key would carry more each frame
                // than the frame before it.
                let mut acting = events
                    .iter()
                    .enumerate()
                    .filter(|(_, event)| is_parameter_key(event) || acts(event));
                let (_, first) = acting.next()?;
                let first_is_the_controls = is_parameter_key(first);
                acting
                    .find(|(_, event)| is_parameter_key(event) != first_is_the_controls)
                    .map(|(position, _)| position)
            });
        let around_a_release = events
            .iter()
            .position(is_parameter_release)
            .filter(|_| parameter_focused)
            .map(|release| if release == 0 { 1 } else { release });
        let after_an_escape = self
            .side_panel
            .is_some()
            .then(|| {
                events
                    .iter()
                    .position(|event| escape_pressed(std::slice::from_ref(event)))
            })
            .flatten()
            .map(|position| position + 1);
        let end = [
            after_a_focus_move,
            after_an_escape,
            where_the_controls_keys_meet_other_input,
            around_a_release,
        ]
        .into_iter()
        .flatten()
        .min();
        if let Some(end) = end.filter(|end| *end < raw_input.events.len()) {
            self.carried_input = raw_input.events.split_off(end);
        }
        self.input_let_through = (pass, raw_input.events.len());
        self.focus_was_moved_back = raw_input.events.iter().any(|event| {
            matches!(event, egui::Event::Key { key: egui::Key::Tab, pressed: true, modifiers, .. }
                if modifiers.shift_only())
        });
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

/// Whether `event` is a key a focused dial or fader takes, pressed, repeated or released.
fn is_parameter_key(event: &egui::Event) -> bool {
    matches!(event, egui::Event::Key { key, modifiers, .. }
        if crate::controls::parameter_key(*key, *modifiers).is_some())
}

/// Whether `event` is input that can change something: a key pressed, text, the clipboard, a
/// pointer's button, or an action from assistive technology.
fn acts(event: &egui::Event) -> bool {
    matches!(
        event,
        egui::Event::Key { pressed: true, .. }
            | egui::Event::Text(_)
            | egui::Event::Copy
            | egui::Event::Cut
            | egui::Event::Paste(_)
            | egui::Event::PointerButton { .. }
            | egui::Event::AccessKitActionRequest(_)
    )
}

/// Whether `event` lets go of one of a dial's or a fader's keys.
fn is_parameter_release(event: &egui::Event) -> bool {
    matches!(event, egui::Event::Key { pressed: false, .. }) && is_parameter_key(event)
}

/// Whether `event` is the press of a key that moves the focus: Tab and Shift+Tab, as egui reads
/// them, and the region chords.
fn moves_the_focus(event: &egui::Event, platform: crate::platform::Platform) -> bool {
    let egui::Event::Key {
        key,
        pressed: true,
        modifiers,
        ..
    } = event
    else {
        return false;
    };
    let tab = *key == egui::Key::Tab && (!modifiers.any() || modifiers.shift_only());
    tab || matches!(
        AppCommand::from_press(*key, *modifiers, platform),
        Some(AppCommand::NextRegion | AppCommand::PreviousRegion)
    )
}
