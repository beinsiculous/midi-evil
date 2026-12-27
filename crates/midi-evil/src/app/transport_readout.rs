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

/// Starts another row where the tempo and the meter would not both fit: egui wraps a row before a
/// widget and not before a group of them, which it squeezes into what is left.
fn tempo_and_meter_fit_or_wrap(ui: &mut egui::Ui) {
    const BOTH: f32 = 150.0;
    if ui.available_size_before_wrap().x < BOTH {
        ui.end_row();
    }
}

impl StudioApp {
    pub(super) fn transport_block(&mut self, ui: &mut egui::Ui) {
        let cancelling = self.render_is_cancelling();
        let queued = self.queued_render.is_some();
        // A file or a draft the worker makes is the page's one render, and Play's button stops it.
        let making = self.play_cancels_the_workers_work();
        // A take runs the transport whether or not it has a preview to play.
        let active = self.render_job.is_some() || self.preview.is_some() || self.recorder.is_some();
        let label = if queued || making {
            "CANCEL"
        } else if cancelling {
            "PLAY"
        } else if self.render_job.is_some() {
            "CANCEL"
        } else if active {
            "STOP"
        } else {
            "PLAY"
        };
        let platform = crate::platform::of(ui.ctx());
        let play_key = AppCommand::PlayOrStop
            .hover_shortcut(egui::Key::Space, platform)
            .map(|chord| format!(" · {chord} to play/stop"))
            .unwrap_or_default();
        let play = Refusable::add_sized(
            ui,
            [88.0, 40.0],
            None,
            egui::Button::image_and_text(
                art::control(&self.controls, if active { 5 } else { 4 }),
                label,
            ),
        )
        .on_hover_text(format!("Render and play the song{play_key}"));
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
                [88.0, 40.0],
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
        egui::Frame::new()
            .fill(theme::BACKGROUND)
            .stroke(egui::Stroke::new(1.0, theme::CONTROL_OUTLINE))
            .corner_radius(3)
            .inner_margin(egui::Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        self.transport_readout(ui, active);
                        ui.label(
                            RichText::new(if self.dirty {
                                "• MODIFIED"
                            } else {
                                "• SAVED"
                            })
                            .size(11.0)
                            .color(theme::MUTED),
                        );
                    });
                    let width = if crate::layout::of(ui.ctx()).is_wide() {
                        280.0
                    } else {
                        160.0
                    };
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.project.name)
                                .desired_width(width)
                                .font(egui::FontId::monospace(16.0))
                                .text_color(theme::IVORY)
                                .frame(egui::Frame::NONE),
                        )
                        .named("Project name")
                        .changed()
                    {
                        self.dirty = true;
                    }
                });
            });
        tempo_and_meter_fit_or_wrap(ui);
        ui.vertical(|ui| {
            theme::label(ui, "TEMPO");
            if ui
                .add(
                    egui::DragValue::new(&mut self.project.tempo_bpm)
                        .range(1.0..=999.0)
                        .speed(0.1)
                        .suffix(" BPM"),
                )
                .named("Tempo in beats per minute")
                .changed()
            {
                self.dirty = true;
            }
        });
        ui.vertical(|ui| {
            theme::label(ui, "METER");
            if ui
                .add(
                    egui::DragValue::new(&mut self.project.beats_per_bar)
                        .range(1..=32)
                        .suffix(format!(" / {}", self.project.beat_unit)),
                )
                .named(format!(
                    "Meter, beats per bar over {}",
                    self.project.beat_unit
                ))
                .changed()
            {
                self.dirty = true;
            }
        });
        if crate::layout::of(ui.ctx()).is_wide() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.vertical(|ui| {
                    let position = self.transport_state().position_milliseconds;
                    ui.label(
                        RichText::new(format!(
                            "{:02}:{:02}.{:02}",
                            position / 60_000,
                            position / 1_000 % 60,
                            position / 10 % 100
                        ))
                        .monospace()
                        .size(22.0)
                        .color(theme::IVORY),
                    );
                    theme::label(ui, format!("STEREO  /  {} Hz", self.project.sample_rate));
                });
            });
        }
    }

    /// The readout: what is shown keeps counting; what a screen reader is given is the
    /// announcer's on-demand name, with fixed help as its description. Enter, a click or the
    /// accessibility tree's click reads it again; Space is left to the transport.
    fn transport_readout(&mut self, ui: &mut egui::Ui, active: bool) {
        let state = self.transport_state();
        let (bar, beat) = speech::bar_and_beat(state.position_tick, state.meter);
        let place = state
            .rendering
            .and_then(speech::rendering_shown)
            .unwrap_or_else(|| format!("BAR {bar} BEAT {beat}"));
        let shown = format!(
            "{}  ·  {place}",
            if state.playing == PlayingState::Stopped {
                "READY".to_owned()
            } else {
                state.playing.word().to_uppercase()
            }
        );
        let galley = ui.painter().layout_no_wrap(
            shown,
            egui::FontId::proportional(11.0),
            if active { theme::GREEN } else { theme::MUTED },
        );
        let (rect, _) =
            ui.allocate_exact_size(galley.size() + egui::vec2(6.0, 4.0), egui::Sense::hover());
        let response = ui.interact(rect, readout_id(), egui::Sense::click());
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
