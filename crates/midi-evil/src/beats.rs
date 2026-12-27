//! Maxwell's pad instrument with portable banks and song-instrument linking.
//!
//! The pads are one custom-painted stop whose cursor chooses the pad the other controls edit;
//! `cursor` knows its keys, `holds` what each source holds and strikes, `sound_controls` draws the
//! controls beside the pads, `bank` does their commands and `undo` takes the last one back; `edits`
//! counts what was changed, and `absent` is the view while its track's bank is not here to show.
use std::path::PathBuf;

use eframe::egui::{self, Key, Stroke, TextureHandle, vec2};
use evil_beats::{DrumKit, PAD_COUNT, PadInput};
use evil_synth::InsertEffect;
use web_time::Instant;

mod absent;
mod bank;
pub mod cursor;
mod drawing;
mod edits;
pub mod holds;
mod keys;
mod sound_controls;
mod undo;
use absent::NoBank;
use cursor::PadCommand;
use drawing::{pad_at, pad_rect, paint_pad};
pub use edits::BankState;
use edits::Edits;
use holds::{PadHolds, Strike};
use keys::KEYS;
use sound_controls::Heard;
use undo::SampleUndo;

use crate::{
    accessibility::Accessible,
    announcer::Announcer,
    dialogs::Dialogs,
    escape::FocusBefore,
    fingers::FingerPhase,
    live_output::{LiveOutput, LivePads, LiveRefusal, LiveState, PadStrike, RepeatHit},
    live_sound::{LiveSound, StruckBy},
    regions::{self, Region},
    speech::pads as speech,
    theme,
};

/// The keys that play the pads, for the keyboard notes.
pub fn playing_keys() -> impl Iterator<Item = Key> {
    KEYS.iter().map(|&(key, _)| key)
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Play,
    Edit,
    Mix,
}
#[derive(Clone, Copy, PartialEq)]
enum Action {
    New,
    Starter,
    Open,
    Save,
    Import,
    Export,
    Crop,
    Normalize,
    ApplyEffect,
    UndoSample,
    Clear,
}

impl Action {
    /// The application's command this is: Save everywhere, since it links the bank, and every one
    /// that asks for a file or replaces the bank where files are kept `elsewhere`.
    fn of_the_application(self, elsewhere: bool) -> Option<BankCommand> {
        let command = match self {
            Self::Save => return Some(BankCommand::Save),
            Self::New => BankCommand::New,
            Self::Starter => BankCommand::LabKit,
            Self::Open => BankCommand::Open,
            Self::Import => BankCommand::LoadPad,
            Self::Export => BankCommand::SavePad,
            Self::Crop | Self::Normalize | Self::ApplyEffect | Self::UndoSample | Self::Clear => {
                return None;
            }
        };
        elsewhere.then_some(command)
    }
}

#[derive(Clone, Copy)]
pub struct PadHit {
    pub slot: u8,
    pub velocity: u8,
    pub at: Instant,
}

impl From<RepeatHit> for PadHit {
    fn from(RepeatHit { slot, velocity, at }: RepeatHit) -> Self {
        Self { slot, velocity, at }
    }
}

/// A command that asks for a file, or replaces the bank: the application's own to do, since it
/// alone asks its questions and links a bank to a track. Where files come from a file system the
/// view does all but `Save` itself, with a dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BankCommand {
    New,
    LabKit,
    Open,
    Save,
    LoadPad,
    SavePad,
    /// Load files…, for a track whose bank is not loaded.
    LoadFiles,
}

pub struct BeatsPage {
    kit: DrumKit,
    path: Option<PathBuf>,
    /// The bank's name when it took its file's: renamed since, it is offered under its own.
    name_at_its_path: String,
    saved_path: Option<PathBuf>,
    track_index: Option<usize>,
    edits: Edits,
    banks_taken_up: u64,
    /// Set for a bank taken up from its track and for any that was let go of; one begun or opened
    /// here stays.
    gives_way: bool,
    /// The most samples the pads may hold in all, where there is such a limit.
    sample_limit: Option<usize>,
    /// Why there is no bank to show, while there is none.
    no_bank: Option<NoBank>,
    /// What takes the focus once it is drawn.
    focus_next: Option<FocusNext>,
    /// On a phone, the bank and the controls are in the pads' place.
    controls_shown: bool,
    /// The button that puts them there, once drawn.
    controls_button: Option<egui::Id>,
    selected: usize,
    page: Page,
    velocity: u8,
    repeat: bool,
    rate: u8,
    /// Whether the letters, the digits and Escape are the pads'. Kept for the visit, whatever
    /// bank is taken up.
    letters_play: bool,
    holds: PadHolds,
    /// Where the pads were last drawn.
    drawn_at: Option<egui::Rect>,
    last_hit: [f64; PAD_COUNT],
    /// Whether anything was struck that Silence all has not stopped, sounding yet or not.
    struck_since_silence: bool,
    /// The pads as egui knows them, once drawn.
    pub widget_id: Option<egui::Id>,
    had_focus: bool,
    /// The pad the pads' cursor is on: what their accessible name says and Enter plays. While
    /// they have the focus only a move takes it elsewhere, since a changed name is spoken and a
    /// strike is not; without it, it is on the chosen pad.
    cursor_slot: usize,
    focus_before: FocusBefore,
    player: Option<Box<dyn LivePads>>,
    live_sound: LiveSound,
    /// What a take is still to be given: the last repeats of a player since let go.
    waiting_hits: Vec<PadHit>,
    badge: TextureHandle,
    peaks: [Vec<f32>; PAD_COUNT],
    sample_undo: Option<SampleUndo>,
    sample_effect: InsertEffect,
    tempo_bpm: f32,
}

/// What one drawing of the view is given besides its state.
pub struct Surroundings<'a> {
    pub tempo: f32,
    pub dialogs: &'a mut dyn Dialogs,
    pub announcer: &'a mut Announcer,
    /// A menu, a list or a window is up, and Escape is its own.
    pub behind_a_popup: bool,
    /// What plays the pads.
    pub output: &'a mut dyn LiveOutput,
}

/// What one drawing of the view did.
#[derive(Default)]
pub struct Outcome {
    /// For a take to record.
    pub hits: Vec<PadHit>,
    /// What its commands say.
    pub said: Option<String>,
    /// What the application is asked to do.
    pub asked: Option<BankCommand>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FocusNext {
    Pads,
    BankName,
}

pub struct BeatsDraft {
    kit: DrumKit,
    path: Option<PathBuf>,
    name_at_its_path: String,
    edits: Edits,
    selected: usize,
    sample_undo: Option<SampleUndo>,
}

impl BeatsDraft {
    pub fn state(&self) -> BankState {
        self.edits.state()
    }

    /// Whether it is unsaved still once a bank was written as it was at `written`.
    pub fn unsaved_after(&mut self, written: BankState, file_name: &str, name: &str) -> bool {
        if self.edits.state().bank == written.bank {
            self.edits.written(written);
            self.path = Some(PathBuf::from(file_name));
            name.clone_into(&mut self.name_at_its_path);
        }
        self.edits.unsaved()
    }
}

impl BeatsPage {
    pub fn new(context: &egui::Context) -> Self {
        let kit = evil_beats::maxwell_kit().unwrap_or_else(|_| DrumKit::empty("Untitled Kit"));
        let peaks = kit_peaks(&kit);
        Self {
            kit,
            path: None,
            name_at_its_path: String::new(),
            saved_path: None,
            track_index: None,
            edits: Edits::of_bank(0),
            banks_taken_up: 0,
            gives_way: false,
            sample_limit: None,
            no_bank: None,
            focus_next: None,
            controls_shown: false,
            controls_button: None,
            selected: 0,
            page: Page::Play,
            velocity: 100,
            repeat: false,
            rate: 16,
            letters_play: true,
            holds: PadHolds::default(),
            drawn_at: None,
            last_hit: [f64::NEG_INFINITY; PAD_COUNT],
            struck_since_silence: false,
            widget_id: None,
            had_focus: false,
            cursor_slot: 0,
            focus_before: FocusBefore::default(),
            player: None,
            live_sound: LiveSound::saying(&speech::LIVE_SOUND),
            waiting_hits: Vec::new(),
            badge: crate::art::load_beats(context),
            peaks,
            sample_undo: None,
            sample_effect: InsertEffect::Bitcrush(evil_synth::Bitcrush::default()),
            tempo_bpm: 120.0,
        }
    }

    pub fn stop(&mut self) {
        if let Some(mut player) = self.player.take() {
            self.waiting_hits
                .extend(player.finish_the_take().into_iter().map(PadHit::from));
            self.live_sound.another_sound();
        }
        self.holds.silence();
        self.struck_since_silence = false;
    }

    /// The last hits of a take that ends now: every repeat due until this moment.
    pub fn finish_the_take(&mut self) -> Vec<PadHit> {
        let mut hits = std::mem::take(&mut self.waiting_hits);
        if let Some(player) = &mut self.player {
            hits.extend(player.finish_the_take().into_iter().map(PadHit::from));
        }
        hits
    }

    /// The front end silenced what sounds because the page was left, and the focus may be back
    /// since: what was held then is let go.
    pub fn page_was_left(&mut self) {
        self.silence();
    }

    /// Whether the letters and digits are the pads' while the view is shown.
    pub fn letters_play(&self) -> bool {
        self.letters_play && self.no_bank.is_none()
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.edits.unsaved()
    }

    /// Which bank is in hand, and how often it was edited.
    pub fn state(&self) -> BankState {
        self.edits.state()
    }

    /// How often `slot` of the bank in hand was edited.
    pub fn pad_edits(&self, slot: usize) -> u64 {
        self.edits.of_the_pad(slot)
    }

    pub fn discard_draft(&mut self) {
        self.stop();
        self.gives_way = true;
        self.edits.keep_all();
    }

    /// The bank in hand is no longer its track's: what was begun with it finds another here, though
    /// nothing takes its place until the view is drawn.
    pub fn let_the_bank_go(&mut self) {
        self.discard_draft();
        self.another_bank();
    }

    pub fn take_draft(&mut self) -> Option<BeatsDraft> {
        self.stop();
        if !self.edits.unsaved() {
            return None;
        }
        let draft = BeatsDraft {
            kit: std::mem::replace(&mut self.kit, DrumKit::empty("Untitled Kit")),
            path: self.path.take(),
            name_at_its_path: std::mem::take(&mut self.name_at_its_path),
            edits: self.edits,
            selected: self.selected,
            sample_undo: self.sample_undo.take(),
        };
        self.another_bank();
        Some(draft)
    }

    pub fn restore_draft(&mut self, draft: BeatsDraft, track_index: usize) {
        self.load_instrument(draft.kit, draft.path, track_index);
        self.choose(draft.selected);
        self.sample_undo = draft.sample_undo;
        self.name_at_its_path = draft.name_at_its_path;
        self.edits = draft.edits;
    }

    pub fn relink_track(&mut self, track_index: usize) {
        self.track_index = Some(track_index);
    }

    /// Whether the bank in hand gives way to its track's own kit, once that is another file. What
    /// is unsaved never does.
    pub fn gives_way(&self) -> bool {
        self.gives_way && !self.has_unsaved_changes()
    }

    pub fn load_instrument(&mut self, kit: DrumKit, path: Option<PathBuf>, track_index: usize) {
        self.stop();
        self.gives_way = true;
        self.saved_path = None;
        self.track_index = Some(track_index);
        self.take_up(kit, path);
        self.peaks = kit_peaks(&self.kit);
    }

    /// Puts a bank in the place of the one in hand, with nothing of it to save.
    fn take_up(&mut self, kit: DrumKit, path: Option<PathBuf>) {
        self.name_at_its_path.clone_from(&kit.name);
        self.kit = kit;
        self.path = path;
        self.choose(0);
        self.sample_undo = None;
        self.another_bank();
        if self.no_bank.take().is_some_and(|no_bank| no_bank.had_focus) {
            self.focus_next = Some(FocusNext::Pads);
        }
    }

    fn another_bank(&mut self) {
        self.banks_taken_up += 1;
        self.edits = Edits::of_bank(self.banks_taken_up);
    }

    pub fn clear_instrument_link(&mut self) {
        self.track_index = None;
        self.saved_path = None;
    }

    /// The bank saved and not yet linked, and the track it is of, if any.
    pub fn take_saved_bank(&mut self) -> Option<(Option<usize>, PathBuf)> {
        let path = self.saved_path.take()?;
        Some((self.track_index, path))
    }

    pub fn midi_input(&mut self, slot: u8, on: bool, velocity: u8) {
        let slot = usize::from(slot).min(PAD_COUNT - 1);
        if on {
            self.holds.device_pressed(slot, velocity);
        } else {
            self.holds.device_released(slot);
        }
    }

    /// Asks where to save the bank and saves it. What is returned says why it was not; a bank
    /// saved waits for `take_saved_bank`, and is spoken of once it is linked.
    pub fn save(&mut self, dialogs: &mut dyn Dialogs) -> Option<String> {
        self.action(Action::Save, dialogs)
    }

    fn describe(&self, slot: usize) -> String {
        let pad = self.kit.pads[slot].as_ref();
        speech::pad_name(
            slot,
            KEYS[slot].1,
            pad.map(|pad| (pad.voice.name.as_str(), pad.muted)),
        )
    }

    /// Chooses a pad and puts the cursor on it.
    fn choose(&mut self, slot: usize) {
        self.selected = slot;
        self.cursor_slot = slot;
    }

    /// Whether anything still holds this pad.
    #[cfg(test)]
    pub(crate) fn holds(&self, slot: usize) -> bool {
        self.holds.held() & (1 << slot) != 0
    }

    /// The pad the cursor is on, as the status line shows it.
    pub fn pad_under_the_cursor(&self) -> String {
        self.describe(self.cursor_slot)
    }

    /// One of the cursor's keys. A move strikes nothing.
    pub fn cursor_key(&mut self, command: PadCommand, announcer: &mut Announcer) {
        if command == PadCommand::Play {
            self.holds.enter_pressed(self.cursor_slot, self.velocity);
            return;
        }
        match cursor::moved(self.cursor_slot, command) {
            Ok(slot) => self.choose(slot),
            Err(edge) => {
                self.choose(self.cursor_slot);
                announcer.announce(speech::edge_reached(edge));
            }
        }
    }

    /// Draws the view, plays what was struck, and does what its controls ask.
    pub fn show(&mut self, ui: &mut egui::Ui, surroundings: Surroundings<'_>) -> Outcome {
        if self.no_bank.is_some() {
            return self.show_no_bank(ui);
        }
        let Surroundings {
            tempo,
            dialogs,
            announcer,
            behind_a_popup,
            output,
        } = surroundings;
        self.tempo_bpm = tempo;
        self.sample_limit = crate::platform::of(ui.ctx())
            .keeps_files_elsewhere()
            .then_some(crate::files_elsewhere::BANK_SAMPLE_LIMIT);
        let mut heard = Heard::default();
        let escaped = self.is_escaped(ui, behind_a_popup);
        if crate::layout::of(ui.ctx()).is_phone() {
            let silence_asked = self.show_on_a_phone(ui, announcer, &mut heard);
            return self.after_the_drawing(ui, heard, escaped, silence_asked, dialogs, output);
        }
        let silence_asked = self.header(ui);
        self.show_the_sound(ui, &mut heard.said);
        ui.add_space(6.0);
        let body_height = ui.available_height().max(180.0);
        let left_width = if crate::layout::of(ui.ctx()).is_wide() {
            260.0
        } else {
            220.0
        };
        let grid_size = vec2(ui.available_width() - left_width - 16.0, body_height);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                vec2(left_width, body_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_width(left_width);
                    self.sound_controls(ui, body_height, &mut heard);
                },
            );
            ui.add_space(8.0);
            self.pads(ui, grid_size, announcer, heard.action.is_some());
        });
        self.after_the_drawing(ui, heard, escaped, silence_asked, dialogs, output)
    }

    /// The view on a phone: two buttons, over the pads or on a phone on its side beside them, and
    /// the pads in all the rest, or the bank and its controls in the pads' place. Says whether
    /// Silence all was pressed.
    fn show_on_a_phone(
        &mut self,
        ui: &mut egui::Ui,
        announcer: &mut Announcer,
        heard: &mut Heard,
    ) -> bool {
        /// The column of buttons beside the pads.
        const BESIDE: f32 = 104.0;
        const GAP: f32 = 4.0;
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        let whole = ui.available_size();
        let sideways = crate::layout::of(ui.ctx()).sideways;
        let mut silence_asked = false;
        let buttons = |page: &mut Self, ui: &mut egui::Ui, silence_asked: &mut bool| {
            crate::layout::part(ui, "pads-buttons", |ui| {
                let words = if sideways {
                    "Bank"
                } else {
                    "Bank and controls"
                };
                let least = vec2(if sideways { BESIDE } else { 0.0 }, 0.0)
                    .max(crate::layout::of(ui.ctx()).least_button());
                let controls = ui.add(
                    egui::Button::new(words)
                        .selected(page.controls_shown)
                        .min_size(least),
                );
                page.controls_button = Some(controls.id);
                if controls.clicked() {
                    page.controls_shown = !page.controls_shown;
                    // What had the focus may be what goes.
                    controls.request_focus();
                    ui.ctx().request_repaint();
                }
                *silence_asked = crate::fingers::pressed(
                    &ui.add(egui::Button::new(speech::SILENCE_ALL).min_size(least))
                        .explained(speech::SILENCE_HINT),
                );
            });
        };
        let mut rest = |page: &mut Self, ui: &mut egui::Ui, heard: &mut Heard, size: egui::Vec2| {
            if page.controls_shown {
                ui.vertical(|ui| {
                    ui.set_width(size.x);
                    page.letters_and_pages(ui);
                    let height = ui.available_height();
                    page.sound_controls(ui, height, heard);
                });
                page.play_out_of_sight(ui);
            } else {
                page.pads(ui, size, announcer, heard.action.is_some());
            }
        };
        if sideways {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(BESIDE);
                    buttons(self, ui, &mut silence_asked);
                    self.show_the_sound(ui, &mut heard.said);
                });
                rest(self, ui, heard, vec2(whole.x - BESIDE - GAP, whole.y));
            });
        } else {
            ui.horizontal(|ui| buttons(self, ui, &mut silence_asked));
            self.show_the_sound(ui, &mut heard.said);
            let size = ui.available_size();
            rest(self, ui, heard, size);
        }
        silence_asked
    }

    /// What was struck, silenced and asked for in this frame, once everything is drawn.
    fn after_the_drawing(
        &mut self,
        ui: &mut egui::Ui,
        mut heard: Heard,
        escaped: bool,
        silence_asked: bool,
        dialogs: &mut dyn Dialogs,
        output: &mut dyn LiveOutput,
    ) -> Outcome {
        // A window that loses the focus hears no key let go.
        if escaped || silence_asked || !ui.input(|input| input.focused) {
            let was_heard = self.silence();
            if silence_asked || (escaped && was_heard) {
                heard.said.push(speech::SILENCED.to_owned());
            }
        }
        let hits = self.sound(output, &mut heard.said);
        if let Some(action) = heard.action {
            let elsewhere = crate::platform::of(ui.ctx()).keeps_files_elsewhere();
            match action.of_the_application(elsewhere) {
                Some(command) => heard.asked = Some(command),
                None => heard.said.extend(self.action(action, dialogs)),
            }
        }
        if self
            .focus_next
            .take_if(|next| *next == FocusNext::Pads)
            .is_some()
            && let Some(pads) = self.widget_id.or(self.controls_button)
        {
            ui.memory_mut(|memory| memory.request_focus(pads));
        }
        self.focus_before.remember(ui);
        Outcome {
            hits,
            said: (!heard.said.is_empty()).then(|| heard.said.join(" ")),
            asked: heard.asked,
        }
    }

    /// The pads while a panel is in their view's place: what the pointer and fingers held is let
    /// go, and the letters and a device play on.
    pub fn play_covered(&mut self, ui: &mut egui::Ui, surroundings: Surroundings<'_>) -> Outcome {
        if self.no_bank.is_some() {
            return Outcome::default();
        }
        self.tempo_bpm = surroundings.tempo;
        let mut said = Vec::new();
        let escaped = self.is_escaped(ui, surroundings.behind_a_popup);
        self.play_out_of_sight(ui);
        if (escaped || !ui.input(|input| input.focused)) && self.silence() && escaped {
            said.push(speech::SILENCED.to_owned());
        }
        let hits = self.sound(surroundings.output, &mut said);
        self.focus_before.remember(ui);
        Outcome {
            hits,
            said: (!said.is_empty()).then(|| said.join(" ")),
            asked: None,
        }
    }

    /// Without the pads on the screen: what the pointer and fingers held is let go, and the
    /// letters are heard.
    fn play_out_of_sight(&mut self, ui: &egui::Ui) {
        self.widget_id = None;
        self.holds.enter_released();
        self.had_focus = false;
        self.hear_the_letters(ui);
        self.holds.pointer_on(None, self.velocity);
        self.holds.fingers_let_go();
    }

    /// Whether an Escape of this frame is for the pads.
    fn is_escaped(&self, ui: &egui::Ui, behind_a_popup: bool) -> bool {
        self.letters_play
            && ui.input(|input| {
                input.focused && !input.modifiers.any() && input.key_pressed(Key::Escape)
            })
            && self
                .focus_before
                .escape_is_the_instruments(ui, behind_a_popup)
    }

    /// The switch, first since what follows it is played from anywhere, the pages and Silence
    /// all, which it says was pressed.
    fn header(&mut self, ui: &mut egui::Ui) -> bool {
        ui.horizontal_wrapped(|ui| {
            self.letters_and_pages_in_a_row(ui);
            let silenced = crate::fingers::pressed(
                &ui.button(speech::SILENCE_ALL)
                    .explained(speech::SILENCE_HINT),
            );
            /// What the letters' line needs to be read whole.
            const LETTERS: f32 = 270.0;
            if ui.available_size_before_wrap().x > LETTERS {
                theme::label(
                    ui,
                    if self.letters_play {
                        "Z X C V / A S D F / Q W E R / 1 2 3 4"
                    } else {
                        speech::LETTERS_ARE_OFF
                    },
                );
            }
            silenced
        })
        .inner
    }

    fn letters_and_pages(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| self.letters_and_pages_in_a_row(ui));
    }

    fn letters_and_pages_in_a_row(&mut self, ui: &mut egui::Ui) {
        crate::controls::switch(
            ui,
            "pads-letters",
            &mut self.letters_play,
            "LETTER KEYS",
            speech::LETTER_KEYS_PLAY,
        );
        ui.separator();
        for (page, text, name) in [
            (Page::Play, "PLAY", speech::PLAY_PAGE),
            (Page::Edit, "EDIT PAD", speech::EDIT_PAGE),
            (Page::Mix, "OUTPUT", speech::OUTPUT_PAGE),
        ] {
            let button = egui::Button::new(text).selected(self.page == page);
            if ui.add(button).named(name).clicked() {
                self.page = page;
            }
        }
    }

    /// The four by four, one stop with a cursor. It is drawn after the controls, so a digit typed
    /// into a field that has just come into sight is known for the field's.
    fn pads(
        &mut self,
        ui: &mut egui::Ui,
        size: egui::Vec2,
        announcer: &mut Announcer,
        an_action_waits: bool,
    ) {
        let (response, painter) = ui.allocate_painter(size, egui::Sense::click_and_drag());
        let grid = response.rect;
        self.widget_id = Some(response.id);
        crate::custom_editors::register(ui.ctx(), response.id);
        regions::prefer_stop(ui.ctx(), Region::Editor, response.id);
        let pointed_at = ui
            .input(|input| input.pointer.interact_pos())
            .and_then(|position| pad_at(grid, position));
        let fingers = crate::fingers::of(ui.ctx());
        let by_pointer = !fingers.lead();
        let pressed = by_pointer
            && !crate::layout::press_is_cut(ui.ctx())
            && response.is_pointer_button_down_on()
            && ui.input(|input| input.pointer.primary_down());
        let visible = grid.intersect(painter.clip_rect());
        let came_down_here = |change: &crate::fingers::Change| {
            ui.is_enabled() && change.began_on(&response, visible)
        };
        let touched = fingers.changes().iter().any(|change| {
            change.phase == FingerPhase::Pressed
                && came_down_here(change)
                && pad_at(grid, change.at).is_some()
        });
        if (by_pointer && response.clicked_by(egui::PointerButton::Primary))
            || (pressed && ui.input(|input| input.pointer.primary_pressed()))
            || touched
        {
            response.request_focus();
        }
        if response.has_focus() {
            // Without the filter an arrow moves the focus off the pads; Tab stays egui's.
            let arrows = egui::EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            };
            ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, arrows));
        } else if self.had_focus {
            announcer.focus_lost();
        }
        if !response.has_focus() || !ui.input(|input| input.key_down(PadCommand::Play.key())) {
            self.holds.enter_released();
        }
        self.had_focus = response.has_focus();
        self.hear_the_letters(ui);
        let velocity = self.velocity;
        let presses = ui.input(|input| {
            input.num_accesskit_action_requests(response.id, egui::accesskit::Action::Click)
        });
        for _ in 0..presses {
            self.holds.enter_pressed(self.cursor_slot, velocity);
            self.holds.enter_released();
        }
        let tapped = by_pointer
            && !crate::layout::press_is_cut(ui.ctx())
            && response.clicked_by(egui::PointerButton::Primary)
            && ui.input(|input| input.pointer.primary_pressed());
        if tapped {
            // Down and up in one frame.
            self.holds.pointer_on(pointed_at, velocity);
        }
        self.holds
            .pointer_on(pointed_at.filter(|_| pressed), velocity);
        // Pads of another size, or elsewhere, would be struck by moving under a finger that did not,
        // and behind a question they play nothing.
        if fingers.all_gone()
            || !ui.is_enabled()
            || self.drawn_at.replace(grid).is_some_and(|at| at != grid)
        {
            self.holds.fingers_let_go();
        }
        // The pad a finger last came onto, which the cursor goes to.
        let mut last_onto = None;
        for change in fingers.changes() {
            let slot = pad_at(grid, change.at).filter(|_| visible.contains(change.at));
            match change.phase {
                FingerPhase::Pressed if came_down_here(change) => {
                    self.holds.finger_pressed(change.finger, slot, velocity);
                    last_onto = slot.or(last_onto);
                }
                FingerPhase::Pressed => {}
                FingerPhase::Moved => {
                    let onto = self.holds.finger_moved(change.finger, slot, velocity);
                    last_onto = onto.or(last_onto);
                }
                FingerPhase::Lifted | FingerPhase::Cancelled => {
                    self.holds.finger_lifted(change.finger);
                }
            }
        }

        let now = ui.input(|input| input.time);
        // The controls stay on their pad while one is being moved or typed in, or was pressed.
        let may_choose = !an_action_waits
            && !self.focus_before.a_field_has_the_keys(ui)
            && !a_control_is_being_moved(ui, &response);
        for strike in self.holds.strikes() {
            self.last_hit[strike.slot] = now;
            if may_choose {
                self.selected = strike.slot;
            }
        }
        if (pressed || tapped)
            && let Some(slot) = pointed_at
        {
            // The pointer takes the cursor with it, as it does the roll's.
            self.choose(slot);
        }
        // A finger plays on while the other hand works a control, so its slide leaves the controls
        // where a strike does, and nothing moves them from under an action that waits.
        if let Some(slot) = last_onto
            && !an_action_waits
            && (touched || may_choose)
        {
            self.choose(slot);
        }
        // Two quick taps, or a finger that stays, are playing and not a request for the pad's page.
        if by_pointer
            && !crate::layout::press_is_cut(ui.ctx())
            && (response.secondary_clicked() || response.double_clicked())
            && let Some(slot) = pointed_at
        {
            self.choose(slot);
            self.page = Page::Edit;
        }

        let held = self.holds.held();
        for slot in 0..PAD_COUNT {
            let lit = held & (1 << slot) != 0 || now - self.last_hit[slot] < 0.13;
            paint_pad(
                &painter,
                pad_rect(grid, slot),
                slot,
                self.kit.pads[slot].as_ref(),
                &self.peaks[slot],
                self.selected == slot,
                lit,
            );
        }
        if response.has_focus() {
            // The dark line within the light one is seen on a pad as light as the ring itself.
            for (width, color) in [(4.0, theme::INK), (2.0, theme::IVORY)] {
                let outline = Stroke::new(width, color);
                for (rect, radius) in [(grid, 0.0), (pad_rect(grid, self.cursor_slot), 5.0)] {
                    painter.rect_stroke(rect, radius, outline, egui::StrokeKind::Inside);
                }
            }
        } else {
            self.cursor_slot = self.selected;
        }
        let name = announcer.focused_name(response.id, self.pad_under_the_cursor());
        let description = crate::key_help::editor_description(
            crate::key_help::Surface::Pads,
            crate::speech::platform_command_key(),
            crate::platform::of(ui.ctx()),
        );
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_role(egui::accesskit::Role::Canvas);
            node.set_label(name);
            node.set_description(description);
        });
    }

    /// The letters and digits pressed and let go this frame, in the order they came. They play
    /// wherever the focus is while the switch is on, but in a field being typed in or with a
    /// modifier held.
    fn hear_the_letters(&mut self, ui: &egui::Ui) {
        let play = self.letters_play && !self.focus_before.a_field_has_the_keys(ui);
        let slot_of = |key: Key| KEYS.iter().position(|(played, _)| *played == key);
        let velocity = self.velocity;
        let down = ui.input(|input| {
            for event in &input.events {
                let egui::Event::Key {
                    key,
                    pressed,
                    repeat,
                    modifiers,
                    ..
                } = event
                else {
                    continue;
                };
                let Some(slot) = slot_of(*key) else {
                    continue;
                };
                if !pressed {
                    self.holds.letter_released(slot);
                } else if play && !repeat && !modifiers.any() {
                    self.holds.letter_pressed(slot, velocity);
                }
            }
            (0..PAD_COUNT)
                .filter(|&slot| input.key_down(KEYS[slot].0))
                .fold(0, |down, slot| down | 1 << slot)
        });
        self.holds.keep_letters(if play { down } else { 0 });
    }

    /// Why nothing is heard, above the controls for as long as it lasts, and Retry where a player
    /// that comes up by itself has ended.
    fn show_the_sound(&mut self, ui: &mut egui::Ui, said: &mut Vec<String>) {
        let Some(why) = self.live_sound.why_silent().map(str::to_owned) else {
            // The controls after it keep their names for egui, and so the focus.
            ui.skip_ahead_auto_ids(1);
            return;
        };
        ui.scope(|ui| {
            ui.colored_label(theme::RED_TEXT, why);
            if self.live_sound.has_failed()
                && ui
                    .button(crate::speech::keyboard::RETRY_INSTRUMENT)
                    .clicked()
            {
                said.push(self.live_sound.retry().to_owned());
                // The Retry that had the focus goes.
                if let Some(pads) = self.widget_id {
                    ui.memory_mut(|memory| memory.request_focus(pads));
                }
            }
        });
    }

    /// Stops every pad and lets every source's hold go, and says whether there was any to hear
    /// since it was last done.
    fn silence(&mut self) -> bool {
        self.holds.silence();
        if let Some(player) = &mut self.player {
            player.silence();
        }
        self.last_hit = [f64::NEG_INFINITY; PAD_COUNT];
        std::mem::take(&mut self.struck_since_silence)
    }

    /// Brings the player the bank as it is now, sounds this frame's strikes and what is held, and
    /// gives the hits a take records: what sounded, but for a device's own strikes, which it is
    /// given as the device sent them.
    fn sound(&mut self, output: &mut dyn LiveOutput, said: &mut Vec<String>) -> Vec<PadHit> {
        let at = Instant::now();
        let strikes = self.holds.take_strikes();
        self.struck_since_silence |= !strikes.is_empty();
        let struck = if strikes.iter().any(|strike| !strike.by_the_device) {
            Some(StruckBy::ThisPage)
        } else {
            (!strikes.is_empty()).then_some(StruckBy::MidiDevice)
        };
        let mut hits = std::mem::take(&mut self.waiting_hits);
        let state = match self.player_for(output, !strikes.is_empty()) {
            Ok(state) => state,
            Err(sentence) => {
                if output.starts_with_the_view() {
                    self.live_sound.failed(sentence.clone());
                }
                said.push(sentence);
                self.player = None;
                // What is held is not struck late by a device that comes back.
                self.holds.silence();
                return hits;
            }
        };
        said.extend(self.live_sound.follow(state.as_ref(), struck));
        let Some(player) = &mut self.player else {
            return hits;
        };
        if let Err(error) = player.update(&self.kit) {
            said.push(speech::audio_not_updated(&error));
        }
        if let Some(refused) = player.take_refused_change() {
            said.push(match refused {
                LiveRefusal::SamplesTooLarge => speech::LIVE_SOUND.samples_too_large.to_owned(),
                LiveRefusal::Because(reason) => speech::audio_not_updated(&reason),
            });
        }
        if state == Some(LiveState::Ready) {
            let to_sound: Vec<_> = strikes
                .iter()
                .map(|&Strike { slot, velocity, .. }| PadStrike { slot, velocity })
                .collect();
            player.play(
                &to_sound,
                PadInput {
                    held: self.holds.held(),
                    velocity: self.holds.repeat_velocity(self.velocity),
                    repeat: self.repeat.then_some(self.rate),
                    tempo: self.tempo_bpm,
                },
            );
            hits.extend(
                strikes
                    .iter()
                    .filter(|strike| !strike.by_the_device)
                    .map(|strike| PadHit {
                        slot: strike.slot as u8,
                        velocity: strike.velocity,
                        at,
                    }),
            );
        } else {
            // What was pressed meanwhile, or held as it fell asleep, does not sound late: it is
            // pressed again.
            player.silence();
            self.holds.silence();
        }
        hits.extend(player.repeated_hits().into_iter().map(PadHit::from));
        hits
    }

    /// Starts a player if there is none and one is wanted: with the view where one takes a while
    /// to come up, and at the first strike elsewhere. Gives its state, none when there is none, or
    /// says why there can be none.
    fn player_for(
        &mut self,
        output: &mut dyn LiveOutput,
        is_struck: bool,
    ) -> Result<Option<LiveState>, String> {
        let wanted = if output.starts_with_the_view() {
            !self.live_sound.has_failed()
        } else {
            is_struck
        };
        if self.player.is_none() && wanted {
            let started = output.start_pads(&self.kit);
            self.player = Some(started.map_err(|error| speech::audio_not_started(&error))?);
        }
        match self.player.as_ref().map(|player| player.state()) {
            Some(LiveState::Failed(reason)) => Err(speech::audio_not_started(&reason)),
            state => Ok(state),
        }
    }
}

/// Whether the pointer, or a key held on a parameter, is moving a control other than the pads.
fn a_control_is_being_moved(ui: &egui::Ui, pads: &egui::Response) -> bool {
    let pointer_elsewhere =
        ui.input(|input| input.pointer.any_down()) && !pads.is_pointer_button_down_on();
    let on_a_parameter = ui
        .memory(|memory| memory.focused())
        .is_some_and(|focused| crate::custom_editors::was_parameter(ui.ctx(), focused));
    pointer_elsewhere
        || (on_a_parameter
            && ui.input(|input| {
                crate::controls::PARAMETER_KEYS
                    .iter()
                    .any(|(_, key, _)| input.key_down(*key))
            }))
}

fn kit_peaks(kit: &DrumKit) -> [Vec<f32>; PAD_COUNT] {
    std::array::from_fn(|slot| {
        kit.pads[slot].as_ref().map_or_else(Vec::new, |pad| {
            let chunk_size = pad.voice.samples.len().div_ceil(100).max(1);
            pad.voice
                .samples
                .chunks(chunk_size)
                .enumerate()
                .map(|(index, left_chunk)| {
                    let left_peak = left_chunk
                        .iter()
                        .fold(0.0_f32, |peak, sample| peak.max(sample.abs()));
                    let Some(right) = &pad.voice.right_samples else {
                        return left_peak;
                    };
                    let start = index * chunk_size;
                    let end = (start + left_chunk.len()).min(right.len());
                    right[start..end]
                        .iter()
                        .fold(left_peak, |peak, sample| peak.max(sample.abs()))
                })
                .collect()
        })
    })
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
mod kept_edits {
    #[test]
    fn parked_kit_preserves_edits_and_relinks_to_a_moved_track() {
        let context = eframe::egui::Context::default();
        let mut page = super::BeatsPage::new(&context);
        page.kit.name = "Custom kit".into();
        page.kit.gain = 0.37;
        page.edits.bank_edited();
        let draft = page.take_draft().unwrap();
        assert!(!page.has_unsaved_changes());
        page.restore_draft(draft, 4);
        assert_eq!(page.track_index, Some(4));
        assert_eq!(page.kit.name, "Custom kit");
        assert_eq!(page.kit.gain, 0.37);
        assert!(page.has_unsaved_changes());
    }

    use super::{undo::SoundBefore, *};
    use evil_beats::{DrumPad, SampleDirection};

    #[test]
    fn sample_undo_restores_audio_and_trim_without_reverting_other_controls() {
        let mut pad = DrumPad::new(vec![0.0, 0.25, -0.5, 0.75], 48_000);
        pad.playback_start_frame = 1;
        pad.playback_end_frame = Some(3);
        let original_samples = pad.samples.clone();
        let undo = SoundBefore::capture(&pad);
        pad.crop_to_playback_range().unwrap();
        pad.normalize().unwrap();
        pad.apply_effect(
            &evil_synth::InsertEffect::Bitcrush(evil_synth::Bitcrush {
                bits: 1,
                downsample: 2,
                mix: 1.0,
            }),
            120.0,
        )
        .unwrap();
        pad.direction = SampleDirection::Reverse;
        pad.gain = 0.25;

        undo.restore(&mut pad);
        assert_eq!(pad.samples, original_samples);
        assert_eq!(pad.playback_range(), 1..3);
        assert_eq!(pad.direction, SampleDirection::Reverse);
        assert_eq!(pad.gain, 0.25);

        let mut stereo_pad = DrumPad::new_stereo(
            vec![0.0, 0.25, -0.5, 0.0],
            vec![0.0, -0.75, 0.25, 0.0],
            8_000,
        );
        stereo_pad.playback_start_frame = 1;
        stereo_pad.playback_end_frame = Some(3);
        let original_left = stereo_pad.samples.clone();
        let original_right = stereo_pad.right_samples.clone();
        let undo = SoundBefore::capture(&stereo_pad);
        assert!(stereo_pad.crop_to_playback_range().unwrap());
        assert!(stereo_pad.normalize().unwrap());
        assert_ne!(stereo_pad.samples, original_left);
        assert_ne!(stereo_pad.right_samples, original_right);
        undo.restore(&mut stereo_pad);
        assert_eq!(stereo_pad.samples, original_left);
        assert_eq!(stereo_pad.right_samples, original_right);
        assert_eq!(stereo_pad.playback_range(), 1..3);

        let mut kit = DrumKit::empty("Right only");
        kit.pads[0] = Some(evil_beats::KitPad::new(DrumPad::new_stereo(
            vec![0.0, 0.0],
            vec![0.0, 0.9],
            48_000,
        )));
        let peaks = kit_peaks(&kit);
        assert_eq!(peaks[0], vec![0.0, 0.9]);
    }
}

#[cfg(test)]
#[path = "controls/pad_tests.rs"]
mod hardware_tests;
