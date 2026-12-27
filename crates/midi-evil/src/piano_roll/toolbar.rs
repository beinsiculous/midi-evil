//! The roll's toolbar, one row over the notes: what draws and selects them, and what is done to
//! many at once. Every edit a chord makes has a button here or in the note bar under the roll,
//! because a browser may keep the chord; each button calls the same edit as its chord and is
//! announced as it is.

use eframe::egui;
use evil_project::{EventSequence, Note};

use super::{
    EditedSequence, RollState,
    cursor::{self, Followed},
    edits::{Outcome, RollCommand, Selection},
};
use crate::accessibility::{Accessible, Refusable};
use crate::controls;
use crate::layout::Foldable;
use crate::speech::Unavailable;
use crate::{announcer::Announcer, speech, theme};

/// The toggle that makes the pointer add to the selection without a key held.
const ADD_TO_SELECTION: &str = "Add to selection";

/// What the roll shows, said at the toolbar's end, and the toggle of the panel under it.
#[derive(Default)]
pub struct Header<'a> {
    /// Whether the notes are the track's own or a pattern's, never cut short.
    pub kind: String,
    pub name: String,
    /// None where there is no such panel.
    pub automation: Option<&'a mut bool>,
}

/// What is done to the selected notes, or to all of them.
#[derive(Clone, Copy)]
enum Pressed {
    Quantize,
    Transpose(i16),
    CleanOverlaps,
    Copy,
    Paste,
}

/// The row's least width with every one of those in it, by a finger's sizes as by a mouse's. In
/// less they are in the Edit menu.
const IN_ONE_ROW: f32 = 1_080.0;
/// The row's least width on a phone with Zoom in it. In less it is in the Edit menu.
const WITH_ZOOM: f32 = 350.0;

pub fn show(
    ui: &mut egui::Ui,
    edited: &EditedSequence,
    sequence: &mut dyn EventSequence,
    state: &mut RollState,
    header: Header<'_>,
    announcer: &mut Announcer,
) {
    let mut command = None;
    let mut pressed = None;
    let nothing_copied = state
        .clipboard
        .is_empty()
        .then_some(Unavailable::NothingCopied);
    ui.horizontal(|ui| {
        let layout = crate::layout::of(ui.ctx());
        let phone = layout.is_phone();
        // A low window has a phone's form however wide it is, and the note's menu in this row.
        let in_one_row = !phone && ui.available_width() >= IN_ONE_ROW;
        let zoom_in_the_row = !phone || ui.available_width() >= WITH_ZOOM;
        if phone {
            ui.spacing_mut().item_spacing.x = 4.0;
        }
        if zoom_in_the_row {
            zoom(ui, state, !phone);
        }
        if !phone {
            ui.separator();
        }
        command_button(ui, RollCommand::Add, "Add", &mut command);
        if !phone {
            command_button(ui, RollCommand::SelectAll, "Select all", &mut command);
            add_to_selection(ui, state);
            ui.separator();
        }
        // Of their own ids, which the other arrangement's do not shift.
        crate::layout::part(ui, "roll-operations", |ui| {
            let mut drawn = Foldable::default();
            if in_one_row {
                ui.horizontal(|ui| {
                    quantize(ui, &mut pressed, &mut drawn);
                    let transpose = controls::menu_that_stays(ui, "Transpose", |ui| {
                        transpositions(ui, &mut pressed, &mut drawn);
                    });
                    drawn.control("Transpose", &transpose);
                    after_transpose(ui, nothing_copied, &mut pressed, &mut drawn, announcer);
                    if pressed.is_some_and(|pressed| !matches!(pressed, Pressed::Transpose(_))) {
                        // A pointer closes the menu by pressing outside it; a key does not.
                        egui::Popup::close_all(ui.ctx());
                    }
                });
            } else {
                let edit = controls::menu_that_stays(ui, "Edit", |ui| {
                    if !zoom_in_the_row {
                        zoom(ui, state, true);
                    }
                    if phone {
                        command_button(ui, RollCommand::SelectAll, "Select all", &mut command);
                        add_to_selection(ui, state);
                    }
                    quantize(ui, &mut pressed, &mut drawn);
                    theme::label(ui, "TRANSPOSE");
                    transpositions(ui, &mut pressed, &mut drawn);
                    after_transpose(ui, nothing_copied, &mut pressed, &mut drawn, announcer);
                    if pressed.is_some_and(|pressed| !matches!(pressed, Pressed::Transpose(_))) {
                        ui.close();
                    }
                });
                if pressed.is_some_and(|pressed| !matches!(pressed, Pressed::Transpose(_))) {
                    // The item that was chosen goes with its menu.
                    edit.request_focus();
                }
                drawn.opener(&edit);
            }
            drawn.keep_the_focus(ui.ctx(), "roll-operations");
        });
        if layout.sideways {
            super::note_bar::in_the_toolbar(ui, edited, sequence, state, announcer);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(automation) = header.automation {
                let shown = egui::Button::new("Automation").selected(*automation);
                if ui.add(shown).clicked() {
                    *automation = !*automation;
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                theme::label(ui, header.kind);
                ui.add(
                    egui::Label::new(egui::RichText::new(header.name).color(theme::PURPLE))
                        .truncate(),
                );
            });
        });
    });
    if let Some(pressed) = pressed {
        run(pressed, edited, sequence, state, announcer);
    }
    if let Some(command) = command {
        super::run_a_buttons_command(ui, sequence, state, edited, command, announcer);
    }
}

/// How much of the song a point is; `in_numbers` with its value and its name beside it.
fn zoom(ui: &mut egui::Ui, state: &mut RollState, in_numbers: bool) {
    let zoom = state.zoom;
    let slider = egui::Slider::new(&mut state.zoom, 0.25..=3.0);
    let slider = ui
        .scope(|ui| {
            if in_numbers {
                ui.add(slider.text("Zoom"))
            } else {
                ui.spacing_mut().slider_width = 72.0;
                ui.add(slider.show_value(false)).named("Zoom")
            }
        })
        .inner;
    if slider.interact_pointer_pos().is_some() && crate::layout::press_is_cut(ui.ctx()) {
        // egui's slider follows the pointer in the frame its drag ends.
        state.zoom = zoom;
    }
}

fn command_button(
    ui: &mut egui::Ui,
    candidate: RollCommand,
    label: &str,
    command: &mut Option<RollCommand>,
) {
    if ui
        .add(crate::layout::short_button(ui.ctx(), label))
        .on_hover_text(chord_hint(candidate))
        .clicked()
    {
        *command = Some(candidate);
    }
}

fn add_to_selection(ui: &mut egui::Ui, state: &mut RollState) {
    // Framed like its neighbours whether on or off, so it reads as a control; the selected
    // state is what a screen reader hears as pressed.
    let adding = egui::Button::new(ADD_TO_SELECTION).selected(state.adding_to_selection);
    if ui
        .add(adding)
        .explained(
            "Clicking a note adds it to the selection or takes it out, and dragging over \
             notes adds them, as with Shift held. Clicking empty space draws no note.",
        )
        .clicked()
    {
        state.adding_to_selection = !state.adding_to_selection;
    }
}

fn quantize(ui: &mut egui::Ui, pressed: &mut Option<Pressed>, drawn: &mut Foldable) {
    let button = ui.button("Quantize");
    drawn.control("Quantize", &button);
    if button.clicked() {
        *pressed = Some(Pressed::Quantize);
    }
}

fn transpositions(ui: &mut egui::Ui, pressed: &mut Option<Pressed>, drawn: &mut Foldable) {
    for (label, semitones) in [("−12", -12), ("−1", -1), ("+1", 1), ("+12", 12)] {
        let button = crate::layout::short_button(ui.ctx(), label);
        let button = ui.add(button);
        // In the row they are behind one button.
        drawn.control("Transpose", &button);
        if button.clicked() {
            *pressed = Some(Pressed::Transpose(semitones));
        }
    }
}

fn after_transpose(
    ui: &mut egui::Ui,
    nothing_copied: Option<Unavailable>,
    pressed: &mut Option<Pressed>,
    drawn: &mut Foldable,
    announcer: &mut Announcer,
) {
    for (label, press) in [
        ("Clean overlaps", Pressed::CleanOverlaps),
        ("Copy", Pressed::Copy),
    ] {
        let button = ui.button(label);
        drawn.control(label, &button);
        if button.clicked() {
            *pressed = Some(press);
        }
    }
    let paste = Refusable::add(ui, nothing_copied, egui::Button::new("Paste"));
    drawn.control("Paste", &paste.response);
    if paste.clicked() {
        *pressed = Some(Pressed::Paste);
    }
    if let Some(reason) = paste.refusal() {
        announcer.announce(reason);
    }
}

fn run(
    pressed: Pressed,
    edited: &EditedSequence,
    sequence: &mut dyn EventSequence,
    state: &mut RollState,
    announcer: &mut Announcer,
) {
    let context = edited.context;
    let selection = state.cursor.selection(context).clone();
    // What an operation on the selection reaches: the selected notes, or every note.
    let selected = (!selection.is_empty()).then(|| selection.notes());
    match pressed {
        Pressed::Quantize => whole_sequence(
            sequence,
            state,
            edited,
            announcer,
            Operation {
                done: "Quantized NOTES.",
                keeps_order: KeepsOrder::Yes,
                reach: Reach::SelectionElseAll,
            },
            |sequence| {
                let _ = evil_project::quantize_selected_notes(
                    sequence,
                    edited.grid.snap,
                    selected,
                    edited.grid.pattern_length,
                );
            },
        ),
        Pressed::Transpose(semitones) => whole_sequence(
            sequence,
            state,
            edited,
            announcer,
            Operation {
                done: transposed(semitones),
                keeps_order: KeepsOrder::Yes,
                reach: Reach::SelectionElseAll,
            },
            |sequence| {
                let _ = evil_project::transpose_selected_notes(sequence, semitones, selected);
            },
        ),
        Pressed::CleanOverlaps => whole_sequence(
            sequence,
            state,
            edited,
            announcer,
            Operation {
                done: "Cleaned the overlaps of NOTES.",
                keeps_order: KeepsOrder::No,
                reach: Reach::AllNotes,
            },
            |sequence| {
                evil_project::clean_overlaps(sequence);
            },
        ),
        Pressed::Copy => {
            let notes = sequence.notes();
            state.clipboard = match selected {
                Some(selected) => selected
                    .iter()
                    .filter_map(|&index| notes.get(index).copied())
                    .collect(),
                None => notes.to_vec(),
            };
            announcer.announce(format!(
                "Copied {}.",
                speech::notes_counted(state.clipboard.len())
            ));
        }
        Pressed::Paste => {
            let first_pasted = paste(
                sequence,
                &state.clipboard,
                selection.cursor(),
                edited.grid.pattern_length,
            );
            // The pasted notes are the selection, so they can be placed together.
            let pasted = match first_pasted {
                Some(first) => Selection::of(first, first..sequence.notes().len()),
                None => selection,
            };
            state
                .cursor
                .set_selection(context, pasted, sequence.notes());
            // After the roll's name, which the cursor's move to the first pasted note changes.
            announcer.announce_next_frame(match first_pasted {
                Some(_) => "Pasted.",
                None => "Nothing pasted: the pattern ends here.",
            });
        }
    }
}

/// Whether an operation leaves every note it keeps in its place in the list.
#[derive(Clone, Copy, PartialEq, Eq)]
enum KeepsOrder {
    Yes,
    No,
}

/// Which notes an operation acts on: the editor's own operations act on the selected notes when
/// there are any; Clean overlaps acts on every note whatever is selected.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reach {
    SelectionElseAll,
    AllNotes,
}

/// A whole-sequence operation as the toolbar runs it.
struct Operation {
    /// What was done, with NOTES where the notes it was done to are named.
    done: &'static str,
    keeps_order: KeepsOrder,
    reach: Reach,
}

/// Runs an operation on the whole sequence and keeps the selection on its notes. When the
/// operation keeps the order and drops no note, the indices still name the same notes; otherwise
/// — a re-sort, or Quantize dropping notes past a pattern's end — the selection follows only
/// notes it can prove are the same: all of them, or the cursor's alone, or none, saying so.
fn whole_sequence(
    sequence: &mut dyn EventSequence,
    state: &mut RollState,
    edited: &EditedSequence,
    announcer: &mut Announcer,
    Operation {
        done,
        keeps_order,
        reach,
    }: Operation,
    operation: impl FnOnce(&mut dyn EventSequence),
) {
    let selection = state.cursor.selection(edited.context).clone();
    let before = sequence.notes().to_vec();
    operation(sequence);
    let after = sequence.notes();
    if after == before.as_slice() {
        // Nothing changed, so nothing moved under the selection.
        announcer.announce("Nothing changed.");
        return;
    }
    // A frame late, so that a selection reset, which a listener must hear, is heard first.
    let notes = match (reach, selection.len()) {
        (Reach::AllNotes, _) | (_, 0) => format!("all {}", speech::notes_counted(after.len())),
        (_, 1) => "the selected note".to_owned(),
        (_, count) => format!("the {count} selected notes"),
    };
    announcer.announce_next_frame(done.replace("NOTES", &notes));
    let kept = if selection.is_empty()
        || (keeps_order == KeepsOrder::Yes && after.len() == before.len())
    {
        Followed::Whole(selection)
    } else {
        cursor::followed(&before, &selection, after)
    };
    let (kept, lost) = match kept {
        Followed::Whole(selection) => (selection, None),
        Followed::CursorOnly(selection) => (selection, Some(Outcome::SelectionNarrowed)),
        Followed::Lost => (Selection::none(), Some(Outcome::SelectionReset)),
    };
    if let Some(text) = lost.and_then(|lost| speech::describe_outcome(lost, edited.origin)) {
        announcer.announce(text);
    }
    state.cursor.set_selection(edited.context, kept, after);
}

fn transposed(semitones: i16) -> &'static str {
    match semitones {
        12 => "Moved NOTES an octave up.",
        1 => "Moved NOTES a semitone up.",
        -1 => "Moved NOTES a semitone down.",
        _ => "Moved NOTES an octave down.",
    }
}

pub(super) fn chord_hint(command: RollCommand) -> String {
    let (modifier, key) = command.chord();
    let modifier = modifier.prefix(speech::platform_command_key());
    format!("{modifier}{} in the roll", key.name())
}

/// Pastes the clipboard after the cursor's note, or at the start; returns the first pasted
/// note, which the cursor moves to. Notes a shared pattern cannot hold are left out.
fn paste(
    sequence: &mut dyn EventSequence,
    clipboard: &[Note],
    cursor: Option<usize>,
    pattern_length: Option<u64>,
) -> Option<usize> {
    let origin = clipboard
        .iter()
        .map(|note| note.start_tick)
        .min()
        .unwrap_or(0);
    let destination = cursor
        .and_then(|index| sequence.notes().get(index))
        .map_or(0, |note| note.start_tick + note.duration_ticks);
    let additions: Vec<_> = clipboard
        .iter()
        .filter_map(|note| {
            let start_tick = destination.checked_add(note.start_tick - origin)?;
            start_tick.checked_add(note.duration_ticks)?;
            Some(Note {
                start_tick,
                ..*note
            })
        })
        .filter(|note| pattern_length.is_none_or(|length| note.start_tick < length))
        .collect();
    let first_pasted = (!additions.is_empty()).then_some(sequence.notes().len());
    sequence.notes_mut().extend(additions);
    first_pasted
}
