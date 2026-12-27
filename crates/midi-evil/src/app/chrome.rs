use super::*;
use crate::accessibility::{Accessible, Refusable};
use crate::key_help;
use crate::platform::{self, Shown};
use crate::{theme, workspace::View};

impl StudioApp {
    pub(super) fn open_about(&mut self) {
        self.show_about = true;
        self.report("The About window is open; Tab reaches it.");
    }

    pub(super) fn about_window(&mut self, context: &egui::Context) {
        if !self.show_about {
            return;
        }
        let mut start = false;
        let mut open = false;
        let mut import = false;
        // Behind the application's question, nothing in a window takes a click or the focus.
        let behind_the_question = self.question_holds_the_application();
        egui::Window::new("Dr. Maxwell's studio")
            .enabled(!behind_the_question)
            .id(egui::Id::unique("about"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .open(&mut self.show_about)
            .show(context, |ui| {
                ui.vertical_centered(|ui| {
                    ui.image((self.splash.id(), egui::vec2(480.0, 288.0)));
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("A little science. A little sonic mischief.")
                            .size(theme::TITLE)
                            .color(theme::IVORY),
                    );
                    ui.label(
                        RichText::new("Compose MIDI, design a sound, make it evil.")
                            .color(theme::MUTED),
                    );
                    ui.add_space(10.0);
                    start = ui
                        .add_sized([280.0, 36.0], egui::Button::new("Start composing"))
                        .clicked();
                    open = ui
                        .add_sized([280.0, 32.0], egui::Button::new("Open project…"))
                        .clicked();
                    import = platform::shows(ui.ctx(), Shown::ImportMidi)
                        && ui
                            .add_sized([280.0, 32.0], egui::Button::new("Import MIDI…"))
                            .clicked();
                    ui.add_space(8.0);
                    theme::label(ui, "MIDI EVIL   /   ORIGINAL SYNTHESIS   /   STEREO SOUND");
                });
            });
        // Anchored, the window draws no title bar to drag; named all the same, should it ever.
        crate::accessibility::name_window_title_bar(context, egui::Id::unique("about"), "About");
        if start {
            self.show_about = false;
            self.go_to_the_view(View::Notes);
            let platform = crate::platform::of(context);
            self.report(crate::speech::piano_roll_opened(
                &key_help::next_region_chord(platform),
                platform,
            ));
        }
        if open {
            self.show_about = false;
            self.open_project();
        }
        if import {
            self.show_about = false;
            self.import_midi();
        }
    }

    /// The Recover rhythm from WAV window: on the desktop its own road of paths and dialogs; where
    /// files are kept elsewhere drawn from the application's recovery, which carries out what it
    /// hands back.
    pub(super) fn recovery_window(&mut self, context: &egui::Context) {
        let platform = crate::platform::of(context);
        if !platform.keeps_files_elsewhere() {
            if let Some(path) = self.recovery.show(context, self.dialogs.as_mut()) {
                self.open_project_path(&path);
            }
            return;
        }
        let view = self.recovery_view();
        let enabled = !self.question_holds_the_application();
        let movable = platform::shows(context, Shown::MovingWindows);
        if let Some(command) = self
            .recovery
            .show_elsewhere(context, &view, enabled, movable)
        {
            self.carry_out_recovery(command);
        }
    }

    /// The keyboard notes, written from each surface's table of chords. One read-only text, so
    /// a screen reader reads it line by line as it would any text.
    pub(super) fn key_help_window(&mut self, context: &egui::Context) {
        if !self.show_key_help {
            return;
        }
        let platform = crate::platform::of(context);
        let mut notes =
            key_help::help_text_on(crate::speech::platform_command_key(), platform, |_| true);
        if platform.keeps_files_elsewhere() {
            let saving = key_help::saving_notes(Some(self.files.saves_by()));
            notes = format!(
                "{notes}\n\n{}\n{}",
                key_help::SAVING_TITLE,
                saving.join("\n")
            );
        }
        // Behind the application's question, nothing in a window takes a click or the focus.
        let behind_the_question = self.question_holds_the_application();
        egui::Window::new("Keyboard notes")
            .enabled(!behind_the_question)
            .id(egui::Id::unique("keyboard-notes"))
            .movable(platform::shows(context, Shown::MovingWindows))
            .open(&mut self.show_key_help)
            .default_width(520.0)
            .default_height(420.0)
            .collapsible(false)
            .show(context, |ui| {
                let scroll =
                    egui::ScrollArea::vertical()
                        .id_salt("keyboard-notes")
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut notes.as_str())
                                    .desired_width(f32::INFINITY),
                            )
                            .named("Keyboard notes, one chord a line");
                        });
                crate::accessibility::name_scroll_bars(ui.ctx(), scroll.id, "Keyboard notes");
            });
        crate::accessibility::name_window_title_bar(
            context,
            egui::Id::unique("keyboard-notes"),
            "Keyboard notes",
        );
    }

    /// What a command did, said once: on the status line a sighted person reads, and to the
    /// screen reader through the announcer. Every command reports through here.
    pub(super) fn report(&mut self, outcome: impl Into<String>) {
        let text = outcome.into();
        self.announcer.announce(text.clone());
        self.status = text;
    }

    /// Says again why a control that was activated while unavailable did nothing.
    pub(super) fn report_refusal(&mut self, control: &Refusable) {
        if let Some(reason) = control.refusal() {
            self.report(reason);
        }
    }

    /// The same for a command that changes what the focused editor says: the outcome is heard
    /// a frame later, after the name.
    pub(super) fn report_after_the_name(&mut self, outcome: impl Into<String>) {
        let text = outcome.into();
        self.announcer.announce_next_frame(text.clone());
        self.status = text;
    }

    /// The same for a command that moves focus to another widget, perhaps not drawn yet: the
    /// outcome is heard once that widget's name has been.
    pub(super) fn report_after_focus_moves(&mut self, outcome: impl Into<String>) {
        let text = outcome.into();
        self.announcer.announce_after_focus_moves(text.clone());
        self.status = text;
    }

    pub(super) fn status_bar(&self, ui: &mut egui::Ui) {
        egui::Panel::bottom("status")
            .exact_size(29.0)
            .frame(theme::panel().inner_margin(egui::Margin::symmetric(12, 5)))
            .show(ui, |ui| {
                // Nothing here is pressed, so the row stays its bar's height for a finger too.
                ui.spacing_mut().interact_size.y = 0.0;
                ui.horizontal(|ui| {
                    let (indicator, _) =
                        ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                    ui.painter().circle_filled(
                        indicator.center(),
                        3.0,
                        if self.dirty {
                            theme::IVORY
                        } else {
                            theme::GREEN
                        },
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(&self.status)
                                .size(theme::CAPTION)
                                .color(theme::MUTED),
                        )
                        .truncate(),
                    )
                    .on_hover_text(&self.status);
                });
            });
    }
}
