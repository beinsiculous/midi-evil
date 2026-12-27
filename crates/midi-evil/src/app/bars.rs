//! The bars above a view: two in a wide window, three in a narrower one and one on a phone on its
//! side, where what they leave off is in the More panel. Each group of controls has an id of its own, so the focus stays on
//! its control when it moves to another bar.

use super::*;
use crate::accessibility::{Accessible, Refusable};
use crate::controls;
use crate::key_help::{self, AppCommand};
use crate::layout::{self, Form, Layout};
use crate::platform::{self, Shown};
use crate::regions::{self, Region};
use crate::speech::Unavailable;
use crate::{theme, workspace::View};

/// Between a bar's edge and what stands in it, above and below.
const BAR_MARGIN: i8 = 4;
/// Between two buttons of a phone's bar.
const PHONE_GAP: f32 = 4.0;
/// A phone on its side at least this wide has the sound's buttons in its bar.
const SOUND_FITS: f32 = 720.0;
/// The height of what stands in the first bar of a wide window, and in every bar for a finger.
const TALL: f32 = 44.0;
/// From this height a field has its caption inside it.
const CAPTION_FITS_INSIDE: f32 = 40.0;

/// One bar, `height` high inside its margins.
fn bar(ui: &mut egui::Ui, name: &str, height: f32, body: impl FnOnce(&mut egui::Ui)) {
    let layout = layout::of(ui.ctx());
    let (beside, above) = match (layout.is_phone(), layout.sideways) {
        (false, _) => (12, BAR_MARGIN),
        (true, false) => (6, 2),
        (true, true) => (6, 0),
    };
    // The panel's height has its edges in it: the frame's line on both sides and the panel's own
    // under it. A row with less room than its buttons need sets each lower than the one before.
    const LINE: i8 = 1;
    let mut frame = theme::panel();
    let mut edges = 3 * LINE;
    if layout.sideways {
        frame = frame.stroke(egui::Stroke::NONE);
        edges = LINE;
    }
    let around = (2 * above - edges).max(0);
    let margin = egui::Margin {
        left: beside,
        right: beside,
        top: around / 2,
        bottom: around - around / 2,
    };
    egui::Panel::top(egui::Id::unique(("bar", name)))
        .exact_size(height + f32::from(around + edges))
        .frame(frame.inner_margin(margin))
        .show(ui, |ui| {
            if layout.is_phone() {
                ui.spacing_mut().item_spacing.x = PHONE_GAP;
            }
            regions::group(ui, Region::Toolbar, |ui| ui.horizontal_centered(body));
        });
}

/// The mark on a button that a list opens from it.
fn a_list_opens(ui: &egui::Ui, button: &egui::Response) {
    const HALF: f32 = 4.0;
    let middle = button.rect.right_center() - egui::vec2(8.0, 0.0);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![
            middle + egui::vec2(-HALF, -HALF / 2.0),
            middle + egui::vec2(HALF, -HALF / 2.0),
            middle + egui::vec2(0.0, HALF / 2.0 + 1.0),
        ],
        theme::MUTED,
        egui::Stroke::NONE,
    ));
}

fn right_end_id(name: &str) -> egui::Id {
    egui::Id::unique(("right-end-of-a-bar", name))
}

/// What is left of a bar before the group at its right end, whose width is known from the frame
/// before.
fn before_the_right_end(ui: &egui::Ui, name: &str) -> f32 {
    let width = ui
        .ctx()
        .data(|data| data.get_temp::<f32>(right_end_id(name)));
    let gap = ui.spacing().item_spacing.x;
    (ui.available_width() - width.unwrap_or(0.0) - gap).max(0.0)
}

/// Draws a group at the right end of its bar, in the order it is read.
fn at_the_right_end(ui: &mut egui::Ui, name: &str, body: impl FnOnce(&mut egui::Ui)) {
    let gap = ui.spacing().item_spacing.x;
    ui.add_space((before_the_right_end(ui, name) + gap - 0.5).max(0.0));
    let mut width = 0.0;
    layout::part(ui, name, |ui| {
        let left = ui.cursor().left();
        body(ui);
        width = (ui.min_rect().right() - left).ceil();
    });
    let id = right_end_id(name);
    if ui.ctx().data(|data| data.get_temp::<f32>(id)) != Some(width) {
        ui.ctx().data_mut(|data| data.insert_temp(id, width));
        ui.ctx().request_repaint();
    }
}

/// A number's field with its caption: inside the field's box, over the number, where the bar is
/// tall enough for both, and else beside it.
fn captioned(
    ui: &mut egui::Ui,
    caption: &str,
    width: f32,
    field: egui::DragValue<'_>,
) -> egui::Response {
    let height = ui.available_height();
    if height < CAPTION_FITS_INSIDE {
        theme::label(ui, caption);
        return ui.add_sized([width, height], field);
    }
    let response = ui.add_sized([width, height.min(TALL)], field);
    ui.painter().text(
        response.rect.center_top() + egui::vec2(0.0, 3.0),
        egui::Align2::CENTER_TOP,
        caption,
        egui::FontId::proportional(theme::CAPTION),
        theme::MUTED,
    );
    response
}

/// What a narrower window shows beside the view, or in its place, when a button in the bars asks.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(super) enum SidePanel {
    /// The track rack, which a wide window always shows.
    Track,
    /// What the narrower bars leave off.
    More,
}

impl SidePanel {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Track => "Track",
            Self::More => "More",
        }
    }
}

/// An Escape that ended a panel's field or closed the panel, until it is let go.
#[derive(Clone, Copy)]
pub(super) struct HeldEscape {
    /// Where the focus was left, which each repeat would take it from.
    pub(super) focus: Option<egui::Id>,
}

/// A row of a panel whose fields have their captions inside them, as in a wide window's bar: beside
/// them they would not fit the panel.
fn tall_row(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), TALL),
        egui::Layout::left_to_right(egui::Align::Center),
        body,
    );
}

impl StudioApp {
    pub(super) fn bars(&mut self, ui: &mut egui::Ui) {
        let layout = layout::of(ui.ctx());
        match layout.form {
            Form::Wide => self.wide_bars(ui, layout),
            Form::Compact => self.compact_bars(ui, layout),
            Form::Phone if layout.sideways => self.sideways_bar(ui, layout),
            Form::Phone => self.phone_bars(ui, layout),
        }
    }

    /// Whether the bars have the sound's buttons. Where they do not, the rack has them.
    pub(super) fn sound_is_in_the_bars(context: &egui::Context) -> bool {
        let layout = layout::of(context);
        match layout.form {
            Form::Wide => false,
            Form::Compact => true,
            Form::Phone => !layout.sideways || context.content_rect().width() >= SOUND_FITS,
        }
    }

    fn phone_bars(&mut self, ui: &mut egui::Ui, layout: Layout) {
        let height = layout.target();
        bar(ui, "first", height, |ui| {
            layout::part(ui, "play-and-record", |ui| self.play_and_record(ui));
            const UNDO_AND_MORE: &str = "undo-and-more";
            let width = before_the_right_end(ui, UNDO_AND_MORE);
            self.readout_box(ui, width);
            at_the_right_end(ui, UNDO_AND_MORE, |ui| {
                self.undo_button(ui);
                self.panel_button(ui, SidePanel::More);
            });
        });
        bar(ui, "second", height, |ui| {
            layout::part(ui, "view-tabs", |ui| {
                let third = (ui.available_width() - 2.0 * PHONE_GAP) / 3.0;
                for (view, label) in View::ALL {
                    if view.is_played() && platform::shows(ui.ctx(), Shown::View(view)) {
                        let size = egui::vec2((third - 8.0).floor(), height);
                        self.view_tab(ui, view, egui::Button::new(label), size);
                    }
                }
                let size = egui::vec2(ui.available_width(), height);
                self.view_list(ui, "Workstation", size, |view| !view.is_played());
            });
        });
        bar(ui, "third", height, |ui| {
            self.panel_button(ui, SidePanel::Track);
            let width = ui.available_width();
            self.sound_buttons(ui, width);
        });
    }

    fn sideways_bar(&mut self, ui: &mut egui::Ui, layout: Layout) {
        let height = layout.target();
        bar(ui, "first", height, |ui| {
            layout::part(ui, "view-tabs", |ui| {
                self.view_list(ui, "View", egui::vec2(106.0, height), |_| true);
            });
            layout::part(ui, "play-and-record", |ui| self.play_and_record(ui));
            /// What the position needs, where the sound takes the rest.
            const POSITION: f32 = 64.0;
            const THE_REST: &str = "right-of-the-position";
            let rest = before_the_right_end(ui, THE_REST);
            if Self::sound_is_in_the_bars(ui.ctx()) {
                self.readout_box(ui, POSITION);
                self.sound_buttons(ui, rest - POSITION - PHONE_GAP);
            } else {
                self.readout_box(ui, rest);
            }
            at_the_right_end(ui, THE_REST, |ui| {
                self.undo_button(ui);
                self.panel_button(ui, SidePanel::Track);
                self.panel_button(ui, SidePanel::More);
            });
        });
    }

    fn wide_bars(&mut self, ui: &mut egui::Ui, layout: Layout) {
        bar(ui, "first", TALL, |ui| {
            layout::part(ui, "mascot", |ui| {
                self.mascot_button(ui);
                ui.label(
                    RichText::new("MIDI EVIL")
                        .size(theme::DISPLAY)
                        .strong()
                        .color(theme::IVORY),
                );
            });
            self.project_and_save(ui);
            ui.separator();
            layout::part(ui, "play-and-record", |ui| self.play_and_record(ui));
            const AFTER_THE_READOUT: &str = "after-the-readout";
            let width = before_the_right_end(ui, AFTER_THE_READOUT);
            self.readout_box(ui, width);
            at_the_right_end(ui, AFTER_THE_READOUT, |ui| {
                self.tempo_field(ui);
                self.meter_field(ui);
                self.section_fields(ui);
            });
        });
        let height = if layout.touch { TALL } else { 32.0 };
        bar(ui, "second", height, |ui| {
            self.view_tabs(ui);
            at_the_right_end(ui, "right-of-the-tabs", |ui| {
                self.snap_switch(ui);
                const MESSAGE: f32 = 300.0;
                let shows_message = ui.ctx().content_rect().width() > 1_120.0 + MESSAGE;
                layout::part(ui, "midi-input", |ui| {
                    self.midi_input_list(ui);
                    if shows_message {
                        self.midi_input.show_message(ui, MESSAGE);
                    }
                });
                self.undo_and_redo(ui);
            });
        });
    }

    fn compact_bars(&mut self, ui: &mut egui::Ui, layout: Layout) {
        let height = layout.target();
        bar(ui, "first", height, |ui| {
            self.project_and_save(ui);
            layout::part(ui, "play-and-record", |ui| self.play_and_record(ui));
            const HISTORY: &str = "history-at-the-right";
            let width = before_the_right_end(ui, HISTORY);
            self.readout_box(ui, width);
            at_the_right_end(ui, HISTORY, |ui| self.undo_and_redo(ui));
        });
        bar(ui, "second", height, |ui| self.view_tabs(ui));
        bar(ui, "third", height, |ui| {
            self.panel_button(ui, SidePanel::Track);
            const TEMPO_AND_MORE: &str = "tempo-and-more";
            let width = before_the_right_end(ui, TEMPO_AND_MORE);
            self.sound_buttons(ui, width);
            at_the_right_end(ui, TEMPO_AND_MORE, |ui| {
                self.tempo_field(ui);
                self.panel_button(ui, SidePanel::More);
            });
        });
    }

    /// The panel of what the narrower bars leave off.
    pub(super) fn more_panel(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .id_salt("more")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                crate::accessibility::following_the_focus(ui, |ui| {
                    let layout = layout::of(ui.ctx());
                    if layout.sideways {
                        // The status line's room is the view's there.
                        ui.label(RichText::new(&self.status).color(theme::MUTED));
                    }
                    if layout.is_phone() {
                        ui.horizontal(|ui| {
                            self.project_and_save(ui);
                            self.redo_button(ui);
                        });
                        ui.add_space(8.0);
                    }
                    theme::label(ui, "SONG NAME");
                    self.song_name(ui, |field| field.desired_width(f32::INFINITY));
                    ui.add_space(8.0);
                    tall_row(ui, |ui| {
                        if layout.is_phone() {
                            self.tempo_field(ui);
                        }
                        self.meter_field(ui);
                    });
                    ui.add_space(8.0);
                    tall_row(ui, |ui| self.section_fields(ui));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| self.snap_switch(ui));
                    ui.add_space(8.0);
                    layout::part(ui, "midi-input", |ui| {
                        ui.horizontal(|ui| self.midi_input_list(ui));
                    });
                    self.midi_input.show_message(ui, f32::INFINITY);
                });
            });
    }

    fn panel_button(&mut self, ui: &mut egui::Ui, panel: SidePanel) {
        let words = match panel {
            SidePanel::Track => format!(
                "Track: {}",
                self.project
                    .tracks
                    .get(self.roll.selected_track)
                    .map_or("none", |track| track.name.as_str())
            ),
            SidePanel::More => "More".to_owned(),
        };
        let button = ui
            .scope_builder(
                egui::UiBuilder::new().scope_id(egui::Id::unique(("panel-button", panel))),
                |ui| {
                    let layout = layout::of(ui.ctx());
                    ui.set_max_width(match (layout.is_phone(), layout.sideways) {
                        (false, _) => 150.0,
                        (true, false) => 116.0,
                        (true, true) => 84.0,
                    });
                    ui.add(
                        egui::Button::new(words)
                            .selected(self.side_panel == Some(panel))
                            .min_size(layout::of(ui.ctx()).least_button())
                            .truncate(),
                    )
                },
            )
            .inner;
        if self.side_panel == Some(panel) {
            self.side_panel_button = Some(button.id);
        }
        if button.clicked() {
            button.request_focus();
            if self.side_panel == Some(panel) {
                self.close_the_side_panel(ui.ctx());
            } else {
                self.side_panel = Some(panel);
                self.side_panel_button = Some(button.id);
                let next = key_help::next_region_chord(crate::platform::of(ui.ctx()));
                self.report(crate::speech::side_panel_opened(panel.name(), &next));
            }
        }
    }

    /// At the end of a frame: the next Escape closes the panel when the focus is in it or on its
    /// button. A field being typed in has the first Escape, or an Enter, which leaves the focus
    /// nowhere, and the next is the panel's.
    pub(super) fn remember_the_focus_in_the_side_panel(&mut self, context: &egui::Context) {
        self.keep_the_focus_as_the_panel_covers(context);
        let typing = context.text_edit_focused();
        let focused = context.memory(|memory| memory.focused());
        if let Some(held) = &mut self.escape_held {
            // The focus may have been moved on since, with the Escape still down.
            held.focus = focused.or(held.focus);
        }
        let was_typed_in = std::mem::take(&mut self.side_panel_is_typed_in);
        let had_it = std::mem::take(&mut self.side_panel_has_the_escape);
        if self.side_panel.is_none() {
            return;
        }
        if let Some(widget) = focused {
            let here = self.side_panel_button == Some(widget)
                || regions::region_of(context, widget) == Some(Region::SidePanel);
            self.side_panel_is_typed_in = here && typing;
            // In the view's place it is what there is to close, wherever the focus is.
            self.side_panel_has_the_escape = (here || self.side_panel_covers) && !typing;
        } else if !context.input(|input| input.pointer.any_pressed()) {
            self.side_panel_has_the_escape = was_typed_in || had_it || self.side_panel_covers;
        }
    }

    /// A panel that came over the view, or left it, took the control with the focus away: the focus
    /// goes to the button that closes the panel.
    fn keep_the_focus_as_the_panel_covers(&mut self, context: &egui::Context) {
        if !std::mem::take(&mut self.side_panel_covering_changed) {
            return;
        }
        let lost = context
            .memory(|memory| memory.focused())
            .is_some_and(|focused| {
                context.viewport(|viewport| !viewport.this_pass.widgets.contains(focused))
            });
        if let Some(button) = self.side_panel_button.filter(|_| lost) {
            context.memory_mut(|memory| memory.request_focus(button));
        }
    }

    /// Which of this frame's events are an Escape that already did its work here, held and
    /// repeating: it does nothing more, and the focus egui took for it goes back.
    pub(super) fn held_escape_repeats(
        &mut self,
        context: &egui::Context,
        events: &[egui::Event],
    ) -> Vec<bool> {
        let mut repeats = vec![false; events.len()];
        for (event, is_a_repeat) in events.iter().zip(&mut repeats) {
            let Some(held) = self.escape_held else {
                break;
            };
            if let egui::Event::Key {
                key: egui::Key::Escape,
                pressed,
                repeat,
                ..
            } = event
            {
                if *pressed && *repeat {
                    *is_a_repeat = true;
                    if let Some(focus) = held.focus {
                        context.memory_mut(|memory| memory.request_focus(focus));
                    }
                } else {
                    self.escape_held = None;
                }
            }
        }
        repeats
    }

    /// Shows a view that was asked for by name: a panel in its place goes, and one beside it stays.
    pub(super) fn go_to_the_view(&mut self, view: View) {
        if self.side_panel_covers {
            self.side_panel = None;
            self.side_panel_button = None;
        }
        self.select_view(view);
    }

    /// Closes the panel there is, and gives the focus to the button that opened it.
    pub(super) fn close_the_side_panel(&mut self, context: &egui::Context) {
        let Some(panel) = self.side_panel.take() else {
            return;
        };
        if let Some(button) = self.side_panel_button.take() {
            context.memory_mut(|memory| memory.request_focus(button));
        }
        self.report(crate::speech::side_panel_closed(panel.name()));
    }

    fn view_tabs(&mut self, ui: &mut egui::Ui) {
        // The six with their pictures; without them they fit the narrowest Compact.
        const WITH_PICTURES: f32 = 660.0;
        let pictures = ui.available_width() >= WITH_PICTURES;
        let height = ui.available_height();
        let sheet = self.controls.clone();
        layout::part(ui, "view-tabs", |ui| {
            for (index, (view, label)) in View::ALL.into_iter().enumerate() {
                if !platform::shows(ui.ctx(), Shown::View(view)) {
                    continue;
                }
                let picture = match view {
                    View::Keyboard => 7,
                    View::Pads => 8,
                    _ => index,
                };
                let button = if pictures {
                    egui::Button::image_and_text(art::control(&sheet, picture), label)
                } else {
                    egui::Button::new(label)
                };
                self.view_tab(ui, view, button, egui::vec2(height.max(TALL), height));
            }
        });
    }

    /// A view's own button in a row of them. It is the same control in each form, whichever
    /// others stand before it.
    fn view_tab(
        &mut self,
        ui: &mut egui::Ui,
        view: View,
        button: egui::Button<'_>,
        least: egui::Vec2,
    ) {
        layout::part(ui, view.name(), |ui| {
            let tab = self.a_view(ui, view, button, least);
            ui.data_mut(|data| data.insert_temp(tab_memory(view), Some(tab.id)));
        });
    }

    /// A view's button, in a row of them or in a list.
    fn a_view(
        &mut self,
        ui: &mut egui::Ui,
        view: View,
        button: egui::Button<'_>,
        least: egui::Vec2,
    ) -> egui::Response {
        let tab = ui
            .add_enabled(
                !matches!(view, View::Synth | View::Keyboard) || !self.project.tracks.is_empty(),
                button.selected(self.view() == view).min_size(least),
            )
            .unavailable_because(Unavailable::NoTrack)
            .named(view.name());
        if self.view() == view {
            self.shown_tab = Some(tab.id);
        }
        if tab.clicked() {
            if view == View::Synth
                && self
                    .patch_lab
                    .as_ref()
                    .is_none_or(|lab| lab.track_index != self.roll.selected_track)
            {
                self.open_patch_lab();
            }
            self.go_to_the_view(view);
        }
        tab
    }

    /// The views a phone has no tab of its own for, behind one button that says which is shown.
    fn view_list(
        &mut self,
        ui: &mut egui::Ui,
        title: &str,
        size: egui::Vec2,
        listed: impl Fn(View) -> bool,
    ) {
        let shown = (View::ALL.into_iter()).find(|(view, _)| *view == self.view() && listed(*view));
        let caption = shown.map_or_else(|| title.to_uppercase(), |(_, label)| label.to_owned());
        let name = match shown {
            Some((view, _)) => format!("{title}: {}", view.name()),
            None => title.to_owned(),
        };
        let button = egui::Button::new(caption)
            .selected(shown.is_some())
            .min_size(size)
            .truncate();
        let mut chosen = false;
        let menu = format!("{title} menu");
        let response = layout::part(ui, title, |ui| {
            controls::menu_of_commands(ui, button, &menu, |ui| {
                for (view, label) in View::ALL {
                    if !listed(view) || !platform::shows(ui.ctx(), Shown::View(view)) {
                        continue;
                    }
                    let least = egui::vec2(140.0, layout::of(ui.ctx()).target());
                    if self
                        .a_view(ui, view, egui::Button::new(label), least)
                        .clicked()
                    {
                        chosen = true;
                        ui.close();
                    }
                }
            })
        });
        let response = response.named(name);
        a_list_opens(ui, &response);
        // A view's own tab, in the form before, went into this list.
        let was_on_its_tab = ui
            .ctx()
            .memory(|memory| memory.focused())
            .is_some_and(|on| {
                View::ALL
                    .into_iter()
                    .any(|(view, _)| listed(view) && tab_of(ui.ctx(), view) == Some(on))
            });
        if chosen || was_on_its_tab {
            // The item goes with its menu.
            response.request_focus();
        }
        if shown.is_some() {
            self.shown_tab = Some(response.id);
        }
    }

    fn mascot_button(&mut self, ui: &mut egui::Ui) {
        let picture = egui::Image::new((self.mascot.id(), egui::vec2(36.0, 36.0)));
        if ui
            .add(
                egui::Button::image(picture)
                    .min_size(layout::of(ui.ctx()).least_button())
                    .frame(false),
            )
            .on_hover_text("About MIDI Evil")
            .named("About MIDI Evil")
            .clicked()
        {
            self.open_about();
        }
    }

    fn project_and_save(&mut self, ui: &mut egui::Ui) {
        layout::part(ui, "project-and-save", |ui| {
            self.project_menu(ui);
            self.save_button(ui);
        });
    }

    fn save_button(&mut self, ui: &mut egui::Ui) {
        let platform = crate::platform::of(ui.ctx());
        if ui
            .add(
                egui::Button::image(art::control(&self.controls, 6))
                    .min_size(layout::of(ui.ctx()).least_button()),
            )
            .on_hover_text(key_help::hover_text(
                "Save project",
                AppCommand::SaveProject,
                egui::Key::S,
                platform,
            ))
            .named("Save project")
            .clicked()
        {
            self.save_project();
        }
    }

    fn project_menu(&mut self, ui: &mut egui::Ui) {
        let platform = crate::platform::of(ui.ctx());
        let shows = |thing| platform::shows(ui.ctx(), thing);
        let shows_import = shows(Shown::ImportMidi);
        let shows_recovery = shows(Shown::RecoverRhythmFromWav);
        let shows_relink = shows(Shown::RelinkMidi);
        let shows_export = shows(Shown::ExportMidi);
        let shows_renders = shows(Shown::WavRenders);
        let shows_stems_and_parts = shows(Shown::StemsAndParts);
        controls::menu_of_commands(ui, egui::Button::new("Project"), "Project menu", |ui| {
            let label = |title, gap, command| key_help::menu_label(title, gap, command, platform);
            let new = label("New", "                 ", AppCommand::NewProject);
            if ui.button(new).clicked() {
                ui.close();
                self.new_project();
            }
            let open = label("Open…", "             ", AppCommand::OpenProject);
            if ui.button(open).clicked() {
                ui.close();
                self.open_project();
            }
            if shows_import && ui.button("Import MIDI…").clicked() {
                ui.close();
                self.import_midi();
            }
            if shows_recovery && ui.button("Recover rhythm from WAV…").clicked() {
                ui.close();
                self.stop_keyboard();
                self.beats.stop();
                self.recovery.open = true;
                self.report("The Recover rhythm from WAV window is open; Tab reaches it.");
            }
            ui.separator();
            let save = label("Save", "                ", AppCommand::SaveProject);
            if ui.button(save).clicked() {
                ui.close();
                self.save_project();
            }
            if ui.button("Save as…").clicked() {
                ui.close();
                self.save_project_as();
            }
            if shows_relink && self.source_midi.is_some() && ui.button("Relink MIDI…").clicked() {
                ui.close();
                self.relink_midi();
            }
            if shows_export || shows_renders {
                ui.separator();
            }
            if shows_export && ui.button("Export MIDI…").clicked() {
                ui.close();
                self.export_midi();
            }
            if shows_renders {
                self.render_menu_items(ui, shows_stems_and_parts);
            }
            ui.separator();
            if ui.button("Keyboard notes…").clicked() {
                ui.close();
                self.show_key_help = true;
                self.report("The Keyboard notes window is open; Tab reaches it.");
            }
            if ui.button("About MIDI Evil").clicked() {
                ui.close();
                self.open_about();
            }
        });
    }

    /// The Project menu's renders, which write a WAV file each; the stems and parts where they are
    /// shown.
    fn render_menu_items(&mut self, ui: &mut egui::Ui, shows_stems_and_parts: bool) {
        if ui.button("Render WAV…").clicked() {
            ui.close();
            self.render_audio();
        }
        if ui.button("Render section WAV…").clicked() {
            ui.close();
            self.render_section_audio();
        }
        if !shows_stems_and_parts {
            return;
        }
        if ui.button("Track stems…").clicked() {
            ui.close();
            self.render_track_stems();
        }
        if ui.button("Arrangement parts…").clicked() {
            ui.close();
            self.render_arrangement_parts();
        }
    }

    fn undo_and_redo(&mut self, ui: &mut egui::Ui) {
        self.undo_button(ui);
        self.redo_button(ui);
    }

    fn undo_button(&mut self, ui: &mut egui::Ui) {
        let platform = crate::platform::of(ui.ctx());
        layout::part(ui, "undo", |ui| {
            let undo = Refusable::add(
                ui,
                (!self.history.can_undo()).then_some(Unavailable::NothingToUndo),
                egui::Button::new("Undo"),
            )
            .on_hover_text(key_help::hover_text(
                "",
                AppCommand::Undo,
                egui::Key::Z,
                platform,
            ));
            if undo.clicked() {
                self.undo();
            }
            self.report_refusal(&undo);
        });
    }

    fn redo_button(&mut self, ui: &mut egui::Ui) {
        let platform = crate::platform::of(ui.ctx());
        layout::part(ui, "redo", |ui| {
            let redo = Refusable::add(
                ui,
                (!self.history.can_redo()).then_some(Unavailable::NothingToRedo),
                egui::Button::new("Redo"),
            )
            .on_hover_text(key_help::hover_text(
                "",
                AppCommand::Redo,
                egui::Key::Y,
                platform,
            ));
            if redo.clicked() {
                self.redo();
            }
            self.report_refusal(&redo);
        });
    }

    fn tempo_field(&mut self, ui: &mut egui::Ui) {
        layout::part(ui, "tempo", |ui| {
            let field = egui::DragValue::new(&mut self.project.tempo_bpm)
                .range(1.0..=999.0)
                .speed(0.1)
                .suffix(" BPM");
            self.dirty |= captioned(ui, "TEMPO", 80.0, field)
                .named("Tempo in beats per minute")
                .changed();
        });
    }

    fn meter_field(&mut self, ui: &mut egui::Ui) {
        layout::part(ui, "meter", |ui| {
            let beat_unit = self.project.beat_unit;
            let field = egui::DragValue::new(&mut self.project.beats_per_bar)
                .range(1..=32)
                .suffix(format!(" / {beat_unit}"));
            self.dirty |= captioned(ui, "METER", 58.0, field)
                .named(format!("Meter, beats per bar over {beat_unit}"))
                .changed();
        });
    }

    /// The loop, and the bars a song is played from and to.
    fn section_fields(&mut self, ui: &mut egui::Ui) {
        layout::part(ui, "section", |ui| {
            let bar_ticks = piano_roll::bar_ticks(&self.project);
            let mut start = self.transport.start_bar(bar_ticks);
            let mut end = self.transport.end_bar(bar_ticks);
            let mut changed = controls::switch(
                ui,
                "transport-repeat",
                &mut self.transport.repeat,
                "LOOP",
                "Repeat section",
            )
            .changed();
            let field = egui::DragValue::new(&mut start).range(1..=65_536);
            changed |= captioned(ui, "START BAR", 60.0, field)
                .explained("Start playback at the beginning of this bar")
                .named("Start bar")
                .changed();
            let field = egui::DragValue::new(&mut end).range(1..=65_536);
            changed |= captioned(ui, "LOOP END", 56.0, field)
                .explained("The last bar of the section")
                .named("Loop end bar")
                .changed();
            if changed {
                self.transport.set_bars(start, end, bar_ticks);
                self.stop_preview();
            }
        });
    }

    /// The MIDI input and its refresh. What a press of either says is said in the press's own frame.
    fn midi_input_list(&mut self, ui: &mut egui::Ui) {
        self.midi_input.show(ui);
        self.report_midi_input();
    }

    fn snap_switch(&mut self, ui: &mut egui::Ui) {
        layout::part(ui, "snap", |ui| {
            controls::switch(
                ui,
                "record-quantize",
                &mut self.record_quantize,
                "SNAP 1/16",
                "Quantize recording to 1/16",
            );
        });
    }
}

/// Where the control that a view's own tab was, when it was last drawn, is kept.
fn tab_memory(view: View) -> egui::Id {
    egui::Id::unique(("view-tab", view.name()))
}

fn tab_of(context: &egui::Context, view: View) -> Option<egui::Id> {
    context
        .data(|data| data.get_temp(tab_memory(view)))
        .flatten()
}
