//! The note bar, one row under the roll: the commands on the selected notes, each refused with its
//! reason while there is none so that no button leaves from under the focus, and then the
//! cursor's note, field by field. While there is no note, how to get one stands in its place.

use eframe::egui::{self, RichText};
use evil_project::{EventSequence, Note};

use super::{
    EditedSequence, RollState,
    edits::{RollCommand, Selection},
    toolbar::chord_hint,
};
use crate::accessibility::{Accessible, Refusable};
use crate::layout::Foldable;
use crate::{announcer::Announcer, speech, theme};

const COMMANDS: [(RollCommand, &str); 6] = [
    (RollCommand::Mark, "Mark"),
    (RollCommand::Earlier, "Earlier"),
    (RollCommand::Later, "Later"),
    (RollCommand::Shorter, "Shorter"),
    (RollCommand::Longer, "Longer"),
    (RollCommand::Delete, "Delete"),
];

/// What the four fields and their captions take. With less left of the row they are in a menu.
const FIELDS: f32 = 480.0;

/// Which commands stand in the row. The rest are in the Note menu, and on a phone every one is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum InTheRow {
    All,
    /// Delete and then as many as fit of those a finger placing a note presses again and again.
    WhatFits,
    Delete,
}

/// Shows the bar and returns whether it changed a note.
pub fn show(
    ui: &mut egui::Ui,
    edited: &EditedSequence,
    sequence: &mut dyn EventSequence,
    state: &mut RollState,
    announcer: &mut Announcer,
) -> bool {
    super::reconcile(sequence, state, edited, announcer);
    let row = if crate::layout::of(ui.ctx()).is_phone() {
        InTheRow::WhatFits
    } else {
        InTheRow::All
    };
    ui.horizontal(|ui| commands_and_fields(ui, edited, sequence, state, announcer, row))
        .inner
}

/// The Note menu and Delete in the toolbar's row: a phone on its side has no room for the bar.
pub fn in_the_toolbar(
    ui: &mut egui::Ui,
    edited: &EditedSequence,
    sequence: &mut dyn EventSequence,
    state: &mut RollState,
    announcer: &mut Announcer,
) {
    commands_and_fields(ui, edited, sequence, state, announcer, InTheRow::Delete);
}

fn commands_and_fields(
    ui: &mut egui::Ui,
    edited: &EditedSequence,
    sequence: &mut dyn EventSequence,
    state: &mut RollState,
    announcer: &mut Announcer,
    row: InTheRow,
) -> bool {
    let selection = state.cursor.selection(edited.context).clone();
    let cursor = selection
        .cursor()
        .and_then(|index| sequence.notes().get(index).map(|note| (index, *note)));
    let mut pressed = None;
    let mut edited_note = cursor.map(|(_, note)| note);
    let mut command = |ui: &mut egui::Ui, (command, label): (RollCommand, &str)| {
        let refused = (command.needs_a_selection() && cursor.is_none())
            .then_some(speech::Unavailable::NoNoteSelected);
        let button = Refusable::add(ui, refused, egui::Button::new(label))
            .on_hover_text(chord_hint(command));
        if button.clicked() {
            pressed = Some(command);
        }
        if let Some(reason) = button.refusal() {
            announcer.announce(reason);
        }
    };
    if row == InTheRow::All {
        for each in COMMANDS {
            command(ui, each);
        }
        ui.separator();
    }
    if row != InTheRow::All || edited_note.is_some() {
        crate::layout::part(ui, "note-fields", |ui| {
            let mut drawn = Foldable::default();
            if row == InTheRow::All && ui.available_width() >= FIELDS {
                if let Some(note) = &mut edited_note {
                    ui.horizontal(|ui| fields(ui, note, edited, &mut drawn));
                }
            } else {
                let menu = crate::controls::menu_that_stays(ui, "Note", |ui| {
                    if let Some(note) = &mut edited_note {
                        egui::Grid::new("note-fields")
                            .num_columns(2)
                            .show(ui, |ui| fields(ui, note, edited, &mut drawn));
                    }
                    if row != InTheRow::All {
                        egui::Grid::new("note-commands")
                            .num_columns(3)
                            .show(ui, |ui| {
                                for (place, each) in COMMANDS.into_iter().enumerate() {
                                    command(ui, each);
                                    if place % 3 == 2 {
                                        ui.end_row();
                                    }
                                }
                            });
                    }
                });
                drawn.opener(&menu);
            }
            drawn.keep_the_focus(ui.ctx(), "note-fields");
        });
    }
    if row != InTheRow::All {
        let [_, again @ .., delete] = COMMANDS;
        command(ui, delete);
        if row == InTheRow::WhatFits {
            for each in again {
                if ui.available_width() < width_of(ui, each.1) {
                    break;
                }
                command(ui, each);
            }
        }
    } else {
        let said = hint(
            state.adding_to_selection,
            &selection,
            crate::layout::of(ui.ctx()).touch,
        );
        ui.add(
            egui::Label::new(RichText::new(said).size(theme::CAPTION).color(theme::MUTED))
                .truncate(),
        );
    }
    let changed = edited_note.filter(|note| cursor.is_some_and(|(_, before)| before != *note));
    if pressed.is_none() && changed.is_none() {
        return false;
    }
    let before = sequence.notes().to_vec();
    if let Some(command) = pressed {
        super::run_a_buttons_command(ui, sequence, state, edited, command, announcer);
    } else if let (Some((index, _)), Some(note)) = (cursor, changed) {
        // The editor's own edit, so the selection stays on the notes it held even when a twin of
        // one exists.
        sequence.notes_mut()[index] = note;
        state
            .cursor
            .set_selection(edited.context, selection, sequence.notes());
    }
    sequence.notes() != before
}

/// What a button with these words takes of a row.
fn width_of(ui: &egui::Ui, words: &str) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let words = ui
        .painter()
        .layout_no_wrap(words.to_owned(), font, egui::Color32::PLACEHOLDER);
    words.size().x + 2.0 * ui.spacing().button_padding.x
}

fn fields(ui: &mut egui::Ui, note: &mut Note, edited: &EditedSequence, drawn: &mut Foldable) {
    let last_start = edited
        .grid
        .pattern_length
        .unwrap_or(u64::MAX)
        .saturating_sub(1);
    let mut field = |caption: &str, name: &'static str, value: egui::DragValue<'_>| {
        ui.label(caption);
        let field = ui.add(value).named(name);
        drawn.control(name, &field);
        ui.end_row();
    };
    let pitch = egui::DragValue::new(&mut note.pitch).range(0..=127);
    field("Pitch", "Pitch", pitch);
    let velocity = egui::DragValue::new(&mut note.velocity).range(1..=127);
    field("Velocity", "Velocity", velocity);
    let start = egui::DragValue::new(&mut note.start_tick).range(0..=last_start);
    field("Start", "Start in ticks", start);
    let length = egui::DragValue::new(&mut note.duration_ticks).range(1..=1_000_000);
    field("Length", "Length in ticks", length);
}

/// How many notes the commands reach, or how the pointer gets one.
fn hint(adding: bool, selection: &Selection, touch: bool) -> String {
    let marked = selection.marked().len();
    match (adding, selection.len()) {
        (true, _) => "Click a note to add or remove it · Drag over notes to add them · Turn Add \
                      to selection off to draw"
            .to_owned(),
        (false, 0) if touch => "Tap to draw a note · Drag a note to move it · Drag empty space to \
                                scroll"
            .to_owned(),
        (false, 0) => "Click to draw a note · Drag one to move or resize it · Drag from empty \
                       space to select"
            .to_owned(),
        (false, count) if marked > 0 => format!("{count} selected, {marked} marked"),
        (false, count) => format!("{count} selected"),
    }
}
