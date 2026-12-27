//! The side panel: the track rack and the selected track's settings.

use super::bars::SidePanel;
use super::*;
use crate::accessibility::{self, Accessible, Refusable};
use crate::controls;
use crate::platform::{self, Shown};
use crate::regions::{self, Region};
use crate::speech::Unavailable;
use crate::speech::counted;
use crate::workspace::View;

impl StudioApp {
    /// The rack beside every view of a wide window; in a narrower one the panel that was asked
    /// for, beside the view where that leaves the view room, and else in its place. Says whether
    /// it is in the view's place.
    pub(super) fn side_panel(&mut self, ui: &mut egui::Ui) -> bool {
        /// What a view is left at least.
        const VIEW: f32 = 600.0;
        const NARROW: f32 = 264.0;
        if crate::layout::of(ui.ctx()).is_wide() {
            self.side_panel = None;
            egui::Panel::left("tracks")
                .default_size(252.0)
                .min_size(225.0)
                .max_size(340.0)
                .resizable(platform::shows(ui.ctx(), Shown::ResizingPanels))
                .frame(theme::panel())
                .show(ui, |ui| {
                    regions::group(ui, Region::SidePanel, |ui| self.track_rack(ui));
                });
            let handle = "Side panel width, dragged with a pointer";
            accessibility::name_resize_handle(ui, "tracks", handle);
            return false;
        }
        if self.side_panel != Some(SidePanel::Track) {
            // The name's field is not drawn to say it.
            self.finish_track_rename();
        }
        let Some(panel) = self.side_panel else {
            return false;
        };
        // Under an id of its own, so that its controls are the same beside the view and over it.
        let body = |ui: &mut egui::Ui| {
            crate::layout::part(ui, "side-panel", |ui| {
                regions::group(ui, Region::SidePanel, |ui| match panel {
                    SidePanel::Track => self.track_rack(ui),
                    SidePanel::More => self.more_panel(ui),
                });
            });
        };
        if ui.available_width() - NARROW < VIEW {
            egui::CentralPanel::default()
                .frame(theme::panel())
                .show(ui, body);
            return true;
        }
        let beside = match panel {
            SidePanel::Track => egui::Panel::left("track-panel"),
            SidePanel::More => egui::Panel::right("more-panel"),
        };
        beside
            .exact_size(NARROW)
            .resizable(false)
            .frame(theme::panel())
            .show(ui, body);
        false
    }

    fn track_rack(&mut self, ui: &mut egui::Ui) {
        crate::layout::scroll_bars_beside(ui);
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.horizontal(|ui| {
            self.add_track_menu(ui);
            self.track_actions_menu(ui);
        });
        ui.separator();
        let touch = crate::layout::of(ui.ctx()).touch;
        let row = if touch {
            crate::layout::TOUCH_TARGET
        } else {
            34.0
        };
        /// What the chosen track's settings take under the list.
        const SETTINGS: f32 = 300.0;
        const HIGHER_FOR_A_FINGER: f32 = 80.0;
        let settings = SETTINGS + if touch { HIGHER_FOR_A_FINGER } else { 0.0 };
        let two_rows = 2.0 * row + ui.spacing().item_spacing.y;
        let list = (ui.available_height() - settings).max(two_rows);
        let rack = egui::ScrollArea::vertical()
            .id_salt("track-rack")
            .max_height(list)
            .min_scrolled_height(two_rows)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                accessibility::following_the_focus(ui, |ui| {
                    for index in 0..self.project.tracks.len() {
                        let track = &self.project.tracks[index];
                        let instrument = &self.project.instruments[track.instrument];
                        let source = crate::instruments::Sound::from_source(
                            &instrument.source,
                            self.sound_base(),
                        )
                        .name;
                        let selected = self.roll.selected_track == index;
                        let response = ui.add_sized(
                            [ui.available_width(), row],
                            egui::Button::new(
                                RichText::new(format!(
                                    "{:02}   {}{}",
                                    index + 1,
                                    // Before the name, which is cut short where it is long.
                                    if track.muted { "[M]  " } else { "" },
                                    track.name
                                ))
                                .color(if selected {
                                    theme::IVORY
                                } else {
                                    theme::TEXT
                                }),
                            )
                            .selected(selected)
                            .truncate()
                            .stroke(egui::Stroke::new(
                                1.0,
                                if selected {
                                    theme::track_color(index)
                                } else {
                                    theme::BORDER
                                },
                            )),
                        );
                        if selected {
                            regions::prefer_stop(ui.ctx(), Region::SidePanel, response.id);
                        }
                        if response.clicked() {
                            self.select_sound_track(index);
                        }
                        if response.double_clicked() {
                            self.select_sound_track(index);
                            if self.side_panel_covers {
                                self.close_the_side_panel(ui.ctx());
                            }
                            self.select_view(View::Notes);
                        }
                        response.on_hover_text(format!(
                            "{} · {}",
                            source,
                            crate::speech::notes_counted(self.project.tracks[index].notes.len())
                        ));
                    }
                });
            });
        accessibility::name_scroll_bars(ui.ctx(), rack.id, "Track rack");
        ui.separator();
        let mut name_field = None;
        let mut mute_toggled = false;
        // In the Mixer the track's strip has these three.
        let shows_channel = self.view() != View::Mixer;
        let sound_stands_here = !Self::sound_is_in_the_bars(ui.ctx());
        let sounds_counted = self.sounds_counted();
        let settings = egui::ScrollArea::vertical()
            .id_salt("track-settings")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                accessibility::following_the_focus(ui, |ui| {
                    if let Some(track) = self.project.tracks.get_mut(self.roll.selected_track) {
                        theme::label(ui, "SELECTED TRACK");
                        let name = ui
                            .add(
                                egui::TextEdit::singleline(&mut track.name)
                                    .align(egui::Align2::LEFT_CENTER)
                                    .desired_width(f32::INFINITY),
                            )
                            .named("Track name");
                        theme::outline_field(ui, &name);
                        name_field = Some(name);
                    }
                    if name_field.is_some() {
                        theme::label(ui, sounds_counted);
                        if sound_stands_here {
                            let width = ui.available_width();
                            ui.horizontal(|ui| self.sound_buttons(ui, width));
                        }
                        if platform::shows(ui.ctx(), Shown::LoadSoundFiles) {
                            self.load_files_button(ui, self.recorder.is_some());
                        }
                    }
                    if let Some(track) = self.project.tracks.get_mut(self.roll.selected_track) {
                        let instrument = &mut self.project.instruments[track.instrument];
                        if shows_channel {
                            ui.horizontal(|ui| {
                                let channel = ("rack-instrument", track.instrument);
                                crate::controls::owner(ui, channel, |ui| {
                                    ui.add(
                                        crate::controls::Knob::new(
                                            &mut instrument.gain,
                                            0.0..=1.0,
                                            "gain",
                                            "GAIN",
                                            "Gain",
                                        )
                                        .unit(crate::controls::Unit::Percent)
                                        .compact(),
                                    );
                                    ui.add(
                                        crate::controls::Knob::new(
                                            &mut instrument.pan,
                                            -1.0..=1.0,
                                            "pan",
                                            "PAN",
                                            "Pan",
                                        )
                                        .compact(),
                                    );
                                });
                                mute_toggled = crate::controls::switch(
                                    ui,
                                    ("rack-mute", self.roll.selected_track),
                                    &mut track.muted,
                                    "MUTE",
                                    "Mute track",
                                )
                                .changed();
                            });
                        }
                        ui.collapsing("Performance", |ui| {
                            ui.horizontal(|ui| {
                                ui.label("Bend range");
                                ui.add(
                                    egui::DragValue::new(
                                        &mut instrument.pitch_bend_range_semitones,
                                    )
                                    .range(0.01..=24.0)
                                    .suffix(" st"),
                                )
                                .named("Bend range in semitones");
                            });
                            ui.label(format!(
                                "{} · {}",
                                counted(track.pitch_bends.len(), "bend"),
                                counted(track.aftertouch.len(), "pressure event")
                            ));
                            ui.label(counted(track.controllers.len(), "controller event"));
                        });
                    } else {
                        ui.label(
                            RichText::new("Add a track to start your next experiment.")
                                .color(theme::MUTED),
                        );
                    }
                })
            });
        accessibility::name_scroll_bars(ui.ctx(), settings.id, "Selected track settings");
        let selected = self.roll.selected_track;
        if let Some(field) = name_field {
            self.track_name_edited(&field, selected);
        }
        if mute_toggled {
            self.track_mute_toggled(selected);
        }
    }

    fn add_track_menu(&mut self, ui: &mut egui::Ui) {
        let refused = self.structure_refused();
        let add = Refusable::add(ui, refused, egui::Button::new("+ Add track"));
        if refused.is_none() {
            let menu = egui::Popup::menu(&add.response)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
            menu.show(|ui| {
                crate::layout::menu_body(ui, "+ Add track menu", |ui| {
                    if ui.button("Synth track").clicked() {
                        ui.close();
                        self.add_track();
                    }
                    if ui.button("Drum track").clicked() {
                        ui.close();
                        self.add_drum_track();
                    }
                })
            });
        }
        self.report_refusal(&add);
        accessibility::name_menu(ui.ctx(), &add.response, "+ Add track menu");
    }

    fn track_actions_menu(&mut self, ui: &mut egui::Ui) {
        if self.project.tracks.is_empty() {
            return;
        }
        ui.add_enabled_ui(self.structure_refused().is_none(), |ui| {
            let button = egui::Button::new("Track actions");
            controls::menu_of_commands(ui, button, "Track actions menu", |ui| {
                if ui.button("Duplicate track").clicked() {
                    ui.close();
                    self.duplicate_selected_track();
                }
                if ui.button("Move up").clicked() {
                    ui.close();
                    self.move_selected_track(-1);
                }
                if ui.button("Move down").clicked() {
                    ui.close();
                    self.move_selected_track(1);
                }
                ui.separator();
                if ui.button("Delete track").clicked() {
                    ui.close();
                    self.remove_selected_track();
                }
            })
            .unavailable_because(Unavailable::WhileRecording)
        });
    }
}
