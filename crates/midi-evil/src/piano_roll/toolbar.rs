//! The roll's toolbar. Every edit a chord makes has a button here too, because a browser may
//! keep the chord; each button calls the same edit as its chord and is announced as it is.

use eframe::egui;
use evil_project::{EventSequence, Note};

use super::{
    EditedSequence, RollState,
    cursor::{self, Followed},
    edits::{Outcome, RollCommand, Selection},
};
use crate::accessibility::Refusable;
use crate::{announcer::Announcer, speech, theme};

/// The toggle that makes the pointer add to the selection without a key held.
const ADD_TO_SELECTION: &str = "Add to selection";

const COMMAND_BUTTONS: [(RollCommand, &str); 8] = [
    (RollCommand::SelectAll, "Select all"),
    (RollCommand::Mark, "Mark"),
    (RollCommand::Earlier, "Earlier"),
    (RollCommand::Later, "Later"),
    (RollCommand::Shorter, "Shorter"),
    (RollCommand::Longer, "Longer"),
    (RollCommand::Add, "Add"),
    (RollCommand::Delete, "Delete"),
];

pub fn show(
    ui: &mut egui::Ui,
    edited: &EditedSequence,
    sequence: &mut dyn EventSequence,
    state: &mut RollState,
    announcer: &mut Announcer,
) {
    let context = edited.context;
    let selection = state.cursor.selection(context).clone();
    let cursor = selection.cursor();
    // What an operation on the selection reaches: the selected notes, or every note.
    let selected = (!selection.is_empty()).then(|| selection.notes());
    let mut pressed = None;
    ui.horizontal_wrapped(|ui| {
        theme::label(
            ui,
            if edited.grid.pattern_length.is_some() {
                "SHARED PATTERN"
            } else {
                "UNIQUE TIMELINE"
            },
        );
        let zoom = state.zoom;
        let slider = ui.add(egui::Slider::new(&mut state.zoom, 0.25..=3.0).text("Zoom"));
        if slider.interact_pointer_pos().is_some() && crate::layout::press_is_cut(ui.ctx()) {
            // egui's slider follows the pointer in the frame its drag ends.
            state.zoom = zoom;
        }
        if ui.button("Quantize").clicked() {
            whole_sequence(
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
            );
        }
        for (label, semitones) in [("−12", -12), ("−1", -1), ("+1", 1), ("+12", 12)] {
            let button = crate::layout::short_button(ui.ctx(), label);
            if ui.add(button).clicked() {
                whole_sequence(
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
                        let _ =
                            evil_project::transpose_selected_notes(sequence, semitones, selected);
                    },
                );
            }
        }
        if ui.button("Clean overlaps").clicked() {
            whole_sequence(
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
            );
        }
        if ui.button("Copy").clicked() {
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
        if !state.clipboard.is_empty() && ui.button("Paste").clicked() {
            let first_pasted = paste(
                sequence,
                &state.clipboard,
                cursor,
                edited.grid.pattern_length,
            );
            // The pasted notes are the selection, so they can be placed together.
            let pasted = match first_pasted {
                Some(first) => Selection::of(first, first..sequence.notes().len()),
                None => selection.clone(),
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
        ui.separator();
        for (command, label) in COMMAND_BUTTONS {
            let refused = (command.needs_a_selection() && cursor.is_none())
                .then_some(speech::Unavailable::NoNoteSelected);
            let (_, key) = command.chord();
            let button = Refusable::add(ui, refused, egui::Button::new(label))
                .on_hover_text(chord_hint(command, key));
            if button.clicked() {
                pressed = Some(command);
            }
            if let Some(reason) = button.refusal() {
                announcer.announce(reason);
            }
            if command == RollCommand::SelectAll {
                // Framed like its neighbours whether on or off, so it reads as a control; the
                // selected state is what a screen reader hears as pressed.
                let adding =
                    egui::Button::new(ADD_TO_SELECTION).selected(state.adding_to_selection);
                if ui
                    .add(adding)
                    .on_hover_text(
                        "Clicking a note adds it to the selection or takes it out, and dragging \
                         over notes adds them, as with Shift held. Clicking empty space draws \
                         no note.",
                    )
                    .clicked()
                {
                    state.adding_to_selection = !state.adding_to_selection;
                }
            }
        }
    });
    // On a line of its own, cut short where it does not fit: wrapped among the buttons, a hint
    // that changes length with the selection moves the canvas under the pointer.
    let marked = selection.marked().len();
    let hint = match (state.adding_to_selection, selection.len()) {
        (true, _) => "Click a note to add or remove it · Drag over notes to add them · Turn \
                      Add to selection off to draw"
            .to_owned(),
        (false, 0) => "Operations affect all notes · Click to draw · Drag a note to move or \
                       resize · Drag from empty space to select"
            .to_owned(),
        (false, count) if marked > 0 => format!(
            "Operations affect the {count} selected · {marked} marked, which the arrow keys keep · {}",
            if marked == count {
                "M takes the mark off the cursor's note"
            } else {
                "M marks every selected note"
            }
        ),
        (false, 1) => {
            "Operations affect the selected note · Copy/Paste inserts after it".to_owned()
        }
        (false, count) => format!(
            "Operations affect the {count} selected notes · Copy/Paste inserts after the \
             cursor's note"
        ),
    };
    ui.add(egui::Label::new(egui::RichText::new(hint).size(11.0).color(theme::MUTED)).truncate());
    if let Some(command) = pressed {
        let roll_focused = state
            .widget_id
            .is_some_and(|roll| ui.memory(|memory| memory.has_focus(roll)));
        let result = super::run_command(sequence, state, edited, command, announcer);
        // Focused, the roll's name says where the cursor is; from a button pressed elsewhere
        // nothing would, so the note goes with the outcome.
        if !roll_focused {
            announcer.announce(edited.name_of(sequence.notes(), &result.selection));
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

fn chord_hint(command: RollCommand, key: egui::Key) -> String {
    let modifier = command.chord().0.prefix(speech::platform_command_key());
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
