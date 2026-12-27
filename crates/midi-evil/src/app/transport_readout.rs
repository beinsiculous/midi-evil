//! The toolbar's transport block — play, record, the project's state and name, tempo, meter and
//! the clock — and the transport readout in it: one focusable status, present at every window
//! width, that says what the transport is doing. Its name is true whenever it is read and still
//! between reads; the rule for that is the announcer's.

use super::*;
use crate::accessibility::{Accessible, Refusable};
use crate::key_help::AppCommand;
use crate::preview_output::PreviewStart;
use crate::regions::{self, Region};
use crate::speech::{self, Meter, PlayingState, TransportState};

/// How long a render to play goes on between one sentence that says so and the next: rare enough
/// not to talk over the editing that goes on meanwhile.
const STILL_RENDERING_SECONDS: f64 = 10.0;

impl StudioApp {
    pub(super) fn play_and_record(&mut self, ui: &mut egui::Ui) {
        let cancelling = self.render_is_cancelling();
        let queued = self.queued_render.is_some();
        // A file or a draft the worker makes is the page's one render, and Play's button stops it.
        let making = self.play_cancels_the_workers_work();
        // A take runs the transport whether or not it has a preview to play.
        let active = self.render_job.is_some() || self.preview.is_some() || self.recorder.is_some();
        let label = if queued || making {
            "Cancel"
        } else if cancelling {
            "Play"
        } else if self.render_job.is_some() {
            "Cancel"
        } else if active {
            "Stop"
        } else {
            "Play"
        };
        let platform = crate::platform::of(ui.ctx());
        let play_key = AppCommand::PlayOrStop
            .hover_shortcut(egui::Key::Space, platform)
            .map(|chord| format!(" · {chord} to play/stop"))
            .unwrap_or_default();
        let does = match label {
            "Cancel" => "Cancel what is being made",
            "Stop" if self.recorder.is_some() => "End the take",
            "Stop" => "Stop the song",
            _ => "Render and play the song",
        };
        let phone = crate::layout::of(ui.ctx()).is_phone();
        let size = [if phone { 62.0 } else { 88.0 }, ui.available_height()];
        let play = Refusable::add_sized(
            ui,
            size,
            None,
            if phone {
                egui::Button::new(label)
            } else {
                let picture = art::control(&self.controls, if active { 5 } else { 4 });
                egui::Button::image_and_text(picture, label)
            },
        )
        .on_hover_text(format!("{does}{play_key}"));
        // A window may have a Cancel of its own in sight.
        let play = if label == "Cancel" {
            play.named("Cancel the work")
        } else {
            play
        };
        if crate::fingers::pressed(&play.response) {
            if making {
                self.cancel_the_workers_work();
            } else if queued {
                self.stop_transport();
            } else if cancelling {
                self.play(platform);
            } else if self.render_job.is_some() {
                self.cancel_active_render();
            } else if active {
                self.stop_preview_as_asked();
            } else {
                self.play(platform);
            }
        }
        self.report_refusal(&play);
        let record = ui
            .add_sized(
                [if phone { 74.0 } else { size[0] }, size[1]],
                egui::Button::new(if self.recorder.is_some() {
                    "Stop take"
                } else {
                    "Record"
                })
                .selected(self.recorder.is_some()),
            )
            .on_hover_text("Record keyboard, pads or MIDI into the selected track/part");
        if record.clicked() {
            self.toggle_recording(platform);
        }
    }

    /// What the transport is doing, the clock, the section, what a take has caught and whether
    /// the song is saved, and with them the song's name where the bar is high enough for both:
    /// under them for a mouse, and for a finger beside them, each as high as the box.
    pub(super) fn readout_box(&mut self, ui: &mut egui::Ui, width: f32) {
        let layout = crate::layout::of(ui.ctx());
        let mut size = egui::vec2(width.max(0.0), ui.available_height());
        if layout.is_phone() {
            size.y = size.y.min(layout.target());
        }
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        ui.painter().rect_filled(rect, 3.0, theme::BACKGROUND);
        if size.y <= 40.0 || !layout.is_wide() {
            let whole = layout.touch.then_some(rect);
            self.readout_line(ui, rect.shrink2(egui::vec2(8.0, 2.0)), whole, true);
        } else if layout.touch {
            self.readout_beside_the_name(ui, rect);
        } else {
            self.readout_over_the_name(ui, rect);
        }
        ui.painter().rect_stroke(
            rect,
            3.0,
            egui::Stroke::new(1.0, theme::CONTROL_OUTLINE),
            egui::StrokeKind::Inside,
        );
    }

    fn readout_over_the_name(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        /// The height the song's name takes at the foot of the box.
        const NAME: f32 = 23.0;
        /// The width of whether it is saved, beside it.
        const SAVED: f32 = 74.0;
        let (over, foot) = rect.split_top_bottom_at_y(rect.bottom() - NAME);
        self.readout_line(ui, over.shrink2(egui::vec2(8.0, 0.0)), None, false);
        let (field, saved) = foot.split_left_right_at_x(rect.right() - SAVED);
        let margin = egui::Margin {
            left: 10,
            right: 6,
            top: 0,
            bottom: 2,
        };
        self.name_in_the_box(ui, field, margin);
        ui.put(saved, self.saved_or_not());
    }

    fn readout_beside_the_name(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        /// What the readout takes, the clock and whether the song is saved under it.
        const READOUT: f32 = 140.0;
        let (left, field) = rect.split_left_right_at_x(rect.left() + READOUT.min(rect.width()));
        let (over, under) = left
            .shrink2(egui::vec2(8.0, 2.0))
            .split_top_bottom_at_fraction(0.5);
        let mut state = Self::line_of_the_box(ui, "transport-line", over, false);
        self.transport_readout(&mut state, Some(left));
        let mut clock = Self::line_of_the_box(ui, "clock-line", under, false);
        clock.add_space(3.0);
        self.clock(&mut clock);
        clock.add(self.saved_or_not().truncate());
        let caption = egui::Rect::from_min_max(
            field.left_top() + egui::vec2(10.0, 3.0),
            egui::pos2(field.right() - 6.0, field.top() + 17.0),
        );
        let mut words = self.section_in_words();
        if let Some(caught) = self.caught_in_the_take() {
            words = format!("{caught}  ·  {words}");
        }
        let words = RichText::new(words)
            .size(theme::CAPTION)
            .color(theme::MUTED);
        Self::line_of_the_box(ui, "section-line", caption, false)
            .add(egui::Label::new(words).truncate());
        let margin = egui::Margin {
            left: 10,
            right: 6,
            top: 18,
            bottom: 2,
        };
        self.name_in_the_box(ui, field, margin);
    }

    /// Part of the box, with an id of its own, and nothing in it drawn outside it.
    fn line_of_the_box(
        ui: &mut egui::Ui,
        name: &str,
        rect: egui::Rect,
        from_the_right: bool,
    ) -> egui::Ui {
        let layout = if from_the_right {
            egui::Layout::right_to_left(egui::Align::Center)
        } else {
            egui::Layout::left_to_right(egui::Align::Center)
        };
        let mut line = ui.new_child(
            egui::UiBuilder::new()
                .scope_id(egui::Id::unique(name))
                .max_rect(rect)
                .layout(layout),
        );
        line.set_clip_rect(rect.expand(2.0).intersect(ui.clip_rect()));
        // Words that could be selected would take the press from the readout under them.
        line.style_mut().interaction.selectable_labels = false;
        // The part of the box it has, and not the least a row elsewhere is high.
        line.spacing_mut().interact_size.y = rect.height();
        line
    }

    /// The readout and what is said beside it on one line; `whole` is what of the box is the
    /// readout's to press.
    fn readout_line(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        whole: Option<egui::Rect>,
        says_whether_saved: bool,
    ) {
        // The least the readout needs beside the clock.
        const WITH_THE_CLOCK: f32 = 189.0;
        let has_room = rect.width() >= WITH_THE_CLOCK;
        let mut before_the_clock = rect;
        if has_room {
            let mut clock = Self::line_of_the_box(ui, "clock-line", rect, true);
            self.clock(&mut clock);
            before_the_clock.max.x = clock.min_rect().left() - 6.0;
        }
        let mut line = Self::line_of_the_box(ui, "transport-line", before_the_clock, false);
        self.transport_readout(&mut line, whole);
        if !has_room {
            return;
        }
        if says_whether_saved {
            self.add_to_the_line(&mut line, if self.dirty { "MODIFIED" } else { "SAVED" });
        }
        if let Some(caught) = self.caught_in_the_take() {
            self.add_to_the_line(&mut line, &caught);
        }
        self.add_to_the_line(&mut line, &self.section_in_words());
    }

    fn name_in_the_box(&mut self, ui: &mut egui::Ui, field: egui::Rect, margin: egui::Margin) {
        let mut name = Self::line_of_the_box(ui, "song-name", field, false);
        self.song_name(&mut name, |edit| {
            edit.desired_width(field.width() - margin.sum().x)
                .min_size(field.size() - margin.sum())
                .frame(egui::Frame::NONE.inner_margin(margin))
        });
    }

    /// One more thing said on the readout's line, after a dot.
    fn add_to_the_line(&self, ui: &mut egui::Ui, words: &str) {
        let (dot, _) = ui.allocate_exact_size(egui::vec2(3.0, 3.0), egui::Sense::hover());
        ui.painter().circle_filled(dot.center(), 1.2, theme::MUTED);
        let words = RichText::new(words)
            .size(theme::CAPTION)
            .color(theme::MUTED);
        ui.add(egui::Label::new(words).truncate());
    }

    fn caught_in_the_take(&self) -> Option<String> {
        self.recorder.as_ref().map(|recorder| {
            format!(
                "{} IN TAKE",
                speech::counted(recorder.pending_events(), "event").to_uppercase()
            )
        })
    }

    fn saved_or_not(&self) -> egui::Label {
        let words = if self.dirty { "MODIFIED" } else { "SAVED" };
        egui::Label::new(
            RichText::new(words)
                .size(theme::CAPTION)
                .color(theme::MUTED),
        )
    }

    fn section_in_words(&self) -> String {
        if !self.transport.repeat {
            return "PLAY THROUGH TAIL".to_owned();
        }
        let bar_ticks = piano_roll::bar_ticks(&self.project);
        format!(
            "BARS {}–{}",
            self.transport.start_bar(bar_ticks),
            self.transport.end_bar(bar_ticks)
        )
    }

    /// The song's name, `shaped` for where it stands.
    pub(super) fn song_name(
        &mut self,
        ui: &mut egui::Ui,
        shaped: impl for<'t> FnOnce(egui::TextEdit<'t>) -> egui::TextEdit<'t>,
    ) {
        let field = egui::TextEdit::singleline(&mut self.project.name)
            .align(egui::Align2::LEFT_CENTER)
            .font(egui::FontId::monospace(theme::BODY))
            .text_color(theme::IVORY);
        self.dirty |= ui.add(shaped(field)).named("Project name").changed();
    }

    fn clock(&self, ui: &mut egui::Ui) {
        let position = self.transport_state().position_milliseconds;
        ui.label(
            RichText::new(format!(
                "{:02}:{:02}.{:02}",
                position / 60_000,
                position / 1_000 % 60,
                position / 10 % 100
            ))
            .monospace()
            .size(theme::BODY)
            .color(theme::IVORY),
        );
    }

    /// The readout: what is shown keeps counting; what a screen reader is given is the
    /// announcer's on-demand name, with fixed help as its description. Enter, a click or the
    /// accessibility tree's click reads it again; Space is left to the transport. `whole` is all of
    /// it a finger may press, where that is more than its words.
    fn transport_readout(&mut self, ui: &mut egui::Ui, whole: Option<egui::Rect>) {
        let state = self.transport_state();
        let active = state.playing != PlayingState::Stopped;
        let (bar, beat) = speech::bar_and_beat(state.position_tick, state.meter);
        let place = state
            .rendering
            .and_then(speech::rendering_shown)
            .unwrap_or_else(|| format!("BAR {bar} BEAT {beat}"));
        /// The least that holds what the transport is doing beside where it is. In less, Play and
        /// Record say what it is doing.
        const BOTH: f32 = 130.0;
        let (shown, size) = if ui.available_width() >= BOTH {
            let doing = if state.playing == PlayingState::Stopped {
                "READY".to_owned()
            } else {
                state.playing.word().to_uppercase()
            };
            (format!("{doing}  ·  {place}"), theme::CAPTION)
        } else if state.rendering.is_some() {
            (place, theme::CAPTION)
        } else {
            (format!("{bar} . {beat}"), theme::BODY)
        };
        let galley = ui.painter().layout_no_wrap(
            shown,
            egui::FontId::proportional(size),
            if active { theme::GREEN } else { theme::MUTED },
        );
        let (rect, _) =
            ui.allocate_exact_size(galley.size() + egui::vec2(6.0, 4.0), egui::Sense::hover());
        let pressed = whole.unwrap_or(rect);
        // What may be pressed can be more than the line its words are kept to.
        let words = ui.clip_rect();
        ui.set_clip_rect(words.union(pressed));
        let response = ui.interact(pressed, readout_id(), egui::Sense::click());
        ui.set_clip_rect(words);
        if response.clicked_by(egui::PointerButton::Primary) {
            response.request_focus();
        }
        ui.painter()
            .galley(rect.min + egui::vec2(3.0, 2.0), galley, theme::MUTED);
        if response.has_focus() {
            ui.painter().rect_stroke(
                rect,
                2.0,
                egui::Stroke::new(1.5, theme::IVORY),
                egui::StrokeKind::Inside,
            );
        }
        crate::custom_editors::register(ui.ctx(), response.id);
        regions::prefer_stop(ui.ctx(), Region::Toolbar, response.id);
        let name = self.announcer.on_demand_name(
            response.id,
            response.has_focus(),
            speech::describe_transport(&state),
            response.clicked(),
        );
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_role(egui::accesskit::Role::Status);
            node.set_label(name);
            node.set_description(speech::TRANSPORT_READOUT_HELP);
        });
        response.on_hover_text(speech::TRANSPORT_READOUT_HELP);
    }

    /// What the transport is doing now: stopped, rendering, cancelling a render, handing a
    /// rendered sound over to the device, playing or recording. A take that waits for its song
    /// reads as its song does until it begins. Read-only, and asked by the browser gate's bundle
    /// as well as the readout.
    pub fn transport_phase(&self) -> PlayingState {
        let handing_over = self
            .preview
            .as_ref()
            .is_some_and(|preview| preview.start() == PreviewStart::Starting);
        if self.recorder.is_some() && !self.take_waits_for_its_song {
            PlayingState::Recording
        } else if self.render_is_cancelling() {
            PlayingState::Cancelling
        } else if self.render_job.is_some() {
            PlayingState::Rendering
        } else if handing_over {
            PlayingState::HandingOver
        } else if self.preview.is_some() {
            PlayingState::Playing
        } else if self.recorder.is_some() {
            PlayingState::Recording
        } else {
            PlayingState::Stopped
        }
    }

    /// What the transport is doing now, made from live state each time it is asked for.
    pub(super) fn transport_state(&self) -> TransportState {
        let playing = self.transport_phase();
        TransportState {
            playing,
            rendering: (playing == PlayingState::Rendering)
                .then(|| self.render_job.as_ref()?.progress())
                .flatten(),
            tempo_beats_per_minute: self.project.tempo_bpm,
            meter: Meter::of(&self.project),
            position_tick: self.song_playhead_tick(),
            position_milliseconds: self.playing_time().as_millis(),
        }
    }

    /// Says a render elsewhere goes on, to play or to a WAV or a zip, and how far it has got, each time another
    /// `STILL_RENDERING_SECONDS` of it have passed: Play's own words are long gone by then, and
    /// nothing else is heard until the song. A key held down is left to finish first. `now` is
    /// egui's clock, in seconds.
    pub(super) fn say_a_long_render_goes_on(&mut self, now: f64) {
        let to_play = self.platform().renders_elsewhere()
            && self.transport_phase() == PlayingState::Rendering
            && matches!(self.pending_render, Some(PendingRender::Preview { .. }));
        let sentence = if to_play {
            Some(speech::still_rendering(self.transport_state().rendering))
        } else {
            self.files.a_render_to_a_file_goes_on()
        };
        let Some(sentence) = sentence else {
            self.rendering_last_said_at = None;
            return;
        };
        let last_said_at = *self.rendering_last_said_at.get_or_insert(now);
        if now - last_said_at < STILL_RENDERING_SECONDS || self.announcer.is_holding() {
            return;
        }
        self.rendering_last_said_at = Some(now);
        self.announcer.announce(sentence);
    }

    /// How long the song has been playing, by the clock the playhead follows: a take's own
    /// clock while one runs — its preview may have no device, or start late after its render —
    /// else the preview's.
    fn playing_time(&self) -> std::time::Duration {
        match (self.recording_started_at, &self.preview) {
            (Some(started_at), _) => started_at.elapsed(),
            (None, Some(preview)) => preview.position(),
            (None, None) => std::time::Duration::ZERO,
        }
    }

    pub(super) fn song_playhead_tick(&self) -> u64 {
        if self.recording_started_at.is_some() {
            return self.recording_tick();
        }
        if let Some(preview) = &self.preview {
            let elapsed = preview.position().as_secs_f64();
            return match self.previewed_range {
                Some(range) => self.previewed_tick(range, elapsed),
                None => self.tick_at_elapsed(elapsed),
            };
        }
        self.transport.start_tick
    }

    /// Where a preview of `range` is. One that repeats wraps at its end; one that does not stays
    /// there, as when the song's last notes ring out past it.
    pub(super) fn previewed_tick(&self, range: PreviewedRange, elapsed: f64) -> u64 {
        let wrap_at = range.repeats.then_some(range.end_tick);
        crate::recording::recording_tick_at_elapsed(
            &self.project,
            range.start_tick,
            wrap_at,
            elapsed,
        )
        .unwrap_or(range.start_tick)
        // A start past the song's end plays only what still rings there.
        .min(range.end_tick.max(range.start_tick))
    }

    pub(super) fn recording_tick(&self) -> u64 {
        self.recording_tick_offset(0.0)
    }

    #[cfg(test)]
    pub(super) fn recording_tick_at(&self, now: web_time::Instant) -> u64 {
        let Some(started_at) = self.recording_started_at else {
            return self.transport.start_tick;
        };
        self.tick_at_elapsed(now.saturating_duration_since(started_at).as_secs_f64())
    }

    pub(super) fn recording_tick_offset(&self, offset_seconds: f64) -> u64 {
        let Some(started_at) = self.recording_started_at else {
            return self.transport.start_tick;
        };
        self.tick_at_elapsed(started_at.elapsed().as_secs_f64() + offset_seconds)
    }

    pub(super) fn tick_at_elapsed(&self, elapsed: f64) -> u64 {
        let (_, end_tick) = self.transport.range();
        crate::recording::recording_tick_at_elapsed(
            &self.project,
            self.transport.start_tick,
            end_tick,
            elapsed,
        )
        .unwrap_or(self.transport.start_tick)
    }
}

/// The readout's widget, the same whatever the toolbar around it holds, so focus stays on it
/// through a new or opened project.
pub(super) fn readout_id() -> egui::Id {
    egui::Id::unique("transport-readout")
}

#[cfg(test)]
mod tests;
