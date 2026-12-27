//! The sound library window: search, collections, and one button per sound, which assigns it to
//! the selected track.

use super::*;
use crate::accessibility::{Accessible, Refusable};
use crate::instruments::Collection;
use crate::speech::Unavailable;

impl StudioApp {
    /// The remembered entry a listed sound is: itself on the desktop; where files are kept
    /// elsewhere, the entry of the loaded file it is listed for, whose key is the file's bare name.
    fn library_entry_of(
        &self,
        sound: &crate::instruments::Sound,
    ) -> Option<crate::instruments::Sound> {
        if !self.platform().keeps_files_elsewhere() {
            return self.sounds.is_remembered(sound).then(|| sound.clone());
        }
        let entry = crate::instruments::Sound {
            reference: files_elsewhere::last_component(&sound.reference).to_owned(),
            ..sound.clone()
        };
        self.sounds.is_remembered(&entry).then_some(entry)
    }

    pub(super) fn open_sound_library(&mut self) {
        self.sounds.open = true;
        self.report("The Sound library window is open; Tab reaches it.");
    }

    pub(super) fn sound_browser(&mut self, context: &egui::Context) {
        if !self.sounds.open {
            return;
        }
        let Some(current) = self.selected_sound() else {
            return;
        };
        let mut open = true;
        let mut selected = None;
        let mut forgotten = None;
        let mut load = false;
        let mut refusal = None;
        // Behind the application's question, nothing in a window takes a click or the focus.
        let behind_the_question = self.question_holds_the_application();
        let window = egui::Window::new(format!("Sound library / {}", current.kind.label()))
            .enabled(!behind_the_question)
            .id(egui::Id::unique("sound-library"))
            .movable(crate::platform::shows(
                context,
                crate::platform::Shown::MovingWindows,
            ))
            .open(&mut open)
            .default_pos(context.content_rect().center() - egui::vec2(270.0, 250.0))
            .collapsible(false);
        // One scroll is enough for a finger: on a phone the window's.
        let list_height = if crate::layout::of(context).is_phone() {
            f32::INFINITY
        } else {
            320.0
        };
        crate::layout::held_to_the_screen(context, window, egui::vec2(540.0, 400.0))
            .show(context, |ui| crate::layout::window_body(ui, "Sound library", |ui| {
                let query = ui.add(egui::TextEdit::singleline(&mut self.sounds.query)
                    .hint_text("Search sounds or file paths…").desired_width(f32::INFINITY))
                    .named("Search sounds or file paths");
                theme::outline_field(ui, &query);
                ui.horizontal_wrapped(|ui| {
                    for (collection, title) in [(Collection::All, "All sounds"), (Collection::Factory, "Factory"), (Collection::User, "User loaded")] {
                        #[expect(clippy::disallowed_methods, reason = "a collection's tab, not a list's item")]
                        ui.selectable_value(&mut self.sounds.collection, collection, title);
                    }
                    if crate::platform::shows(ui.ctx(), crate::platform::Shown::LoadSoundFiles) {
                        let refused = self.recorder.is_some().then_some(Unavailable::WhileRecording);
                        let button = Refusable::add(ui, refused, egui::Button::new("Load files…"));
                        load = button.clicked();
                        refusal = refusal.or(button.refusal());
                    }
                });
                ui.separator();
                let choices = self.sound_choices(current.kind);
                let list = egui::ScrollArea::vertical().id_salt("sound-list")
                    .max_height(list_height).auto_shrink([false, list_height.is_infinite()])
                    .show(ui, |ui| crate::accessibility::following_the_focus(ui, |ui| {
                        if choices.is_empty() {
                            ui.label("No matching sounds. Clear the search or load an instrument file.");
                        }
                        for sound in &choices {
                            let origin = if sound.user { "USER" } else { "FACTORY" };
                            let detail = if sound.user { sound.reference.as_str() } else { sound.kind.label() };
                            let refused = self.recorder.is_some().then_some(Unavailable::WhileRecording);
                            let choice = Refusable::add(ui, refused, egui::Button::new(
                                format!("{}   ·   {origin}", sound.name))
                                .selected(sound.same_source(&current))
                                .min_size(egui::vec2(ui.available_width(), 36.0))
                                .truncate())
                                .on_hover_text(&sound.reference);
                            if choice.clicked() {
                                selected = Some(sound.clone());
                            }
                            refusal = refusal.or(choice.refusal());
                            if sound.user {
                                ui.add(egui::Label::new(RichText::new(detail).small().color(theme::MUTED)).truncate()).on_hover_text(detail);
                                let forget_hover = if self.platform().remembers_sounds() {
                                    "Keeps the file and project references; removes it from your remembered library"
                                } else {
                                    crate::speech::sounds::BROWSER_FORGET_HOVER
                                };
                                if self.library_entry_of(sound).is_some()
                                    && ui.small_button("Forget library entry").explained(forget_hover).clicked() {
                                    forgotten = Some(sound.clone());
                                }
                            }
                        }
                    }));
                crate::accessibility::name_scroll_bars(ui.ctx(), list.id, "Sound list");
                ui.separator();
                ui.label("Select a sound to assign it. Previous / Next follows this search and collection.");
                let instrument_index = self.project.tracks[self.roll.selected_track].instrument;
                let shared = self.project.tracks.iter().filter(|track| track.instrument == instrument_index).count();
                if shared > 1 {
                    ui.colored_label(theme::IVORY, format!("This instrument is shared by {shared} tracks; they change together."));
                }
                ui.small(if self.platform().remembers_sounds() {
                    "JSON synth patches · EVILKIT drum banks · User files stay in their original locations."
                } else {
                    crate::speech::sounds::BROWSER_LIBRARY_FOOTER
                });
            }));
        crate::accessibility::name_window_title_bar(
            context,
            egui::Id::unique("sound-library"),
            "Sound library",
        );
        self.sounds.open = open;
        if let Some(entry) = forgotten.and_then(|sound| self.library_entry_of(&sound)) {
            self.sounds.forget(&entry);
            if self.platform().keeps_files_elsewhere() {
                self.forget_the_loaded(entry.kind, &entry.reference);
                self.report(crate::speech::sounds::forgot(&entry.name));
            } else {
                self.report(format!(
                    "Forgot {} from your library; the file is untouched.",
                    entry.name
                ));
            }
        }
        if load {
            self.load_sound_files();
        }
        if let Some(reason) = refusal {
            self.report(reason);
        }
        if let Some(sound) = selected {
            self.assign_the_sound_chosen(sound);
        }
    }
}
