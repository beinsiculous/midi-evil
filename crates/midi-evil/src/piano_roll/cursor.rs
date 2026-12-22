//! The roll's selection: identities, not guesses. Notes have no ids, and no comparison of the
//! list before and after can tell a note from its twin, so the selection is kept by whoever
//! changes the list. The roll's own edits set it; undo restores it; a change of what is edited
//! clears it; and only a change nobody accounted for — a whole-sequence operation, a take — is
//! followed by value, under rules strict enough that it never lands on a different note.

use std::collections::HashMap;

use evil_project::Note;

use super::edits::Selection;

/// What the roll is editing. A selection is never compared across a different one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SequenceContext {
    /// Counts documents opened, imported or started, so a selection never survives into another.
    pub document: u64,
    pub track: usize,
    pub part: Option<usize>,
    /// The shared pattern the part plays; an arranger command can change it under the part.
    pub pattern: Option<usize>,
}

impl SequenceContext {
    /// The same document, track and part, whatever pattern the part now plays.
    pub fn is_the_same_part(self, other: Self) -> bool {
        self.document == other.document && self.track == other.track && self.part == other.part
    }
}

/// What reconciling the selection with the notes found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reconciled {
    Unchanged,
    Followed,
    /// Of several selected notes only the cursor's could be found again, and it alone is
    /// selected now.
    Narrowed,
    /// The selection was cleared by something other than the person's own choice.
    Reset,
}

/// A selection after a change the roll did not make.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Followed {
    /// Every selected note, where it now is.
    Whole(Selection),
    /// The cursor's note alone: another selected note could not be proved the same note.
    CursorOnly(Selection),
    /// Not even the cursor's note could be.
    Lost,
}

/// The selection and the notes as it last knew them.
#[derive(Debug, Default)]
pub struct CursorKeeper {
    /// Never an empty selection: no selection is `None`.
    kept: Option<(SequenceContext, Selection)>,
    seen: Option<(SequenceContext, Vec<Note>)>,
}

static NO_SELECTION: Selection = Selection::none();

impl CursorKeeper {
    /// The cursor's index, only within the context it was set in.
    pub fn index(&self, context: SequenceContext) -> Option<usize> {
        self.selection(context).cursor()
    }

    /// The selection, only within the context it was set in.
    pub fn selection(&self, context: SequenceContext) -> &Selection {
        match &self.kept {
            Some((kept_context, selection)) if *kept_context == context => selection,
            _ => &NO_SELECTION,
        }
    }

    /// Sets the selection after an edit the roll made itself, and takes the notes as they now
    /// are.
    pub fn set_selection(
        &mut self,
        context: SequenceContext,
        selection: Selection,
        notes: &[Note],
    ) {
        let selection = selection.within(notes.len());
        self.kept = (!selection.is_empty()).then_some((context, selection));
        self.seen = Some((context, notes.to_vec()));
    }

    /// The person chose another track, part or document: no selection, and nothing to say.
    pub fn clear(&mut self) {
        self.kept = None;
        self.seen = None;
    }

    /// Finds the selected notes again after a change the roll did not make. Call it before the
    /// selection is used in a frame; it is cheap when nothing changed.
    pub fn reconcile(&mut self, context: SequenceContext, notes: &[Note]) -> Reconciled {
        let result = match (self.kept.take(), &self.seen) {
            (None, _) => Reconciled::Unchanged,
            (Some((kept_context, _)), _) if kept_context != context => {
                // Another pattern under the same part — an arranger command made it unique — is
                // not the person's choice; another track, part or document is.
                if kept_context.is_the_same_part(context) {
                    Reconciled::Reset
                } else {
                    Reconciled::Unchanged
                }
            }
            (Some(kept), Some((seen_context, seen_notes)))
                if *seen_context == context && seen_notes.as_slice() == notes =>
            {
                self.kept = Some(kept);
                Reconciled::Unchanged
            }
            (Some((_, selection)), Some((seen_context, seen_notes)))
                if *seen_context == context =>
            {
                match followed(seen_notes, &selection, notes) {
                    Followed::Whole(selection) => {
                        self.kept = Some((context, selection));
                        Reconciled::Followed
                    }
                    Followed::CursorOnly(selection) => {
                        self.kept = Some((context, selection));
                        Reconciled::Narrowed
                    }
                    Followed::Lost => Reconciled::Reset,
                }
            }
            (Some((_, selection)), _) => {
                let selection = selection.within(notes.len());
                if selection.is_empty() {
                    Reconciled::Reset
                } else {
                    self.kept = Some((context, selection));
                    Reconciled::Unchanged
                }
            }
        };
        if self.seen.as_ref().is_none_or(|(seen_context, seen_notes)| {
            *seen_context != context || seen_notes.as_slice() != notes
        }) {
            self.seen = Some((context, notes.to_vec()));
        }
        result
    }
}

/// The selection after a change the roll did not make: every selected note where it now is, when
/// each can be proved the same note; the cursor's note alone when only it can; nothing when the
/// cursor's cannot.
pub fn followed(before: &[Note], selection: &Selection, after: &[Note]) -> Followed {
    let found = follow_all(before, selection.notes(), after);
    let now_at = |index: usize| {
        let place = selection.notes().binary_search(&index).ok()?;
        found[place]
    };
    let Some(cursor) = selection.cursor().and_then(now_at) else {
        return Followed::Lost;
    };
    if found.iter().any(Option::is_none) {
        return Followed::CursorOnly(Selection::one(cursor));
    }
    let anchor = selection.anchor().and_then(now_at).unwrap_or(cursor);
    Followed::Whole(
        Selection::extended(anchor, cursor, found.iter().copied().flatten())
            .marking(selection.marked().iter().copied().filter_map(now_at)),
    )
}

/// Where notes are after a whole-sequence change that may re-sort the list. It follows only a
/// note that was unique by value before and occurs once after; failing that, when the count is
/// unchanged, a note unique by start and pitch on both sides (Clean overlaps shortens the notes
/// it re-sorts). Anything else is `None`: a selection is dropped rather than land on a twin.
/// Every index is answered from one pass over each list: asked note by note, a selection of
/// every note of a long track would scan both lists once for each of them.
fn follow_all(before: &[Note], indices: &[usize], after: &[Note]) -> Vec<Option<usize>> {
    let value = |note: &Note| {
        (
            note.start_tick,
            note.pitch,
            note.duration_ticks,
            note.velocity,
        )
    };
    let onset = |note: &Note| (note.start_tick, note.pitch);
    let values_before = occurrences(before.iter().map(value));
    let values_after = occurrences(after.iter().map(value));
    let onsets_before = occurrences(before.iter().map(onset));
    let onsets_after = occurrences(after.iter().map(onset));
    let once = |occurrence: Option<&Occurrence>| {
        occurrence
            .filter(|occurrence| occurrence.count == 1)
            .map(|occurrence| occurrence.last_index)
    };
    indices
        .iter()
        .map(|&index| {
            let note = before.get(index)?;
            let by_value = once(values_before.get(&value(note)))
                .and_then(|_| once(values_after.get(&value(note))));
            by_value.or_else(|| {
                if before.len() != after.len() {
                    return None;
                }
                once(onsets_before.get(&onset(note)))
                    .and_then(|_| once(onsets_after.get(&onset(note))))
            })
        })
        .collect()
}

/// How often a key occurs in a list, and where it occurred last.
struct Occurrence {
    count: usize,
    last_index: usize,
}

fn occurrences<Key: std::hash::Hash + Eq>(
    keys: impl Iterator<Item = Key>,
) -> HashMap<Key, Occurrence> {
    let mut occurrences = HashMap::new();
    for (index, key) in keys.enumerate() {
        let occurrence = occurrences.entry(key).or_insert(Occurrence {
            count: 0,
            last_index: index,
        });
        occurrence.count += 1;
        occurrence.last_index = index;
    }
    occurrences
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONTEXT: SequenceContext = SequenceContext {
        document: 1,
        track: 0,
        part: None,
        pattern: None,
    };

    fn follow(before: &[Note], index: usize, after: &[Note]) -> Option<usize> {
        follow_all(before, &[index], after)[0]
    }

    impl CursorKeeper {
        fn set(&mut self, context: SequenceContext, index: Option<usize>, notes: &[Note]) {
            self.set_selection(context, Selection::of_cursor(index), notes);
        }
    }

    fn note_at(pitch: u8, start_tick: u64, duration_ticks: u64) -> Note {
        Note {
            pitch,
            velocity: 100,
            start_tick,
            duration_ticks,
        }
    }

    #[test]
    fn an_edit_in_place_by_the_roll_keeps_the_cursor_on_its_note_not_its_twin() {
        let twin = note_at(60, 0, 480);
        let mut notes = vec![twin, twin];
        let mut keeper = CursorKeeper::default();
        keeper.set(CONTEXT, Some(1), &notes);
        for velocity in [90, 80, 70] {
            notes[1].velocity = velocity;
            keeper.set(CONTEXT, keeper.index(CONTEXT), &notes);
            assert_eq!(keeper.reconcile(CONTEXT, &notes), Reconciled::Unchanged);
            assert_eq!(keeper.index(CONTEXT), Some(1));
        }
    }

    #[test]
    fn a_unique_note_is_followed_through_a_re_sort() {
        let before = vec![note_at(72, 120, 120), note_at(71, 120, 240)];
        let after = vec![note_at(71, 120, 240), note_at(72, 120, 120)];
        assert_eq!(follow(&before, 0, &after), Some(1));
    }

    #[test]
    fn a_shortened_note_is_followed_by_start_and_pitch() {
        let before = vec![note_at(60, 0, 960), note_at(60, 480, 480)];
        let after = vec![note_at(60, 0, 480), note_at(60, 480, 480)];
        assert_eq!(follow(&before, 0, &after), Some(0));
    }

    #[test]
    fn a_twin_or_a_vanished_note_is_never_followed() {
        let twin = note_at(60, 0, 480);
        assert_eq!(follow(&[twin, twin], 1, &[twin, twin]), None);
        assert_eq!(follow(&[twin, twin], 1, &[twin]), None);
        assert_eq!(follow(&[twin], 0, &[note_at(61, 0, 480)]), None);
    }

    #[test]
    fn a_change_nobody_accounted_for_follows_or_resets_and_says_which() {
        let mut keeper = CursorKeeper::default();
        let notes = vec![note_at(60, 0, 480), note_at(62, 480, 480)];
        keeper.set(CONTEXT, Some(1), &notes);
        let grown = vec![
            note_at(62, 480, 480),
            note_at(60, 0, 480),
            note_at(64, 0, 120),
        ];
        assert_eq!(keeper.reconcile(CONTEXT, &grown), Reconciled::Followed);
        assert_eq!(keeper.index(CONTEXT), Some(0));
        let twinned = vec![note_at(62, 480, 480), note_at(62, 480, 480)];
        assert_eq!(keeper.reconcile(CONTEXT, &twinned), Reconciled::Reset);
        assert_eq!(keeper.index(CONTEXT), None);
        assert_eq!(keeper.reconcile(CONTEXT, &notes), Reconciled::Unchanged);
    }

    #[test]
    fn another_pattern_under_the_same_part_resets_and_another_track_is_silent() {
        let notes = vec![note_at(60, 0, 480)];
        let part = SequenceContext {
            part: Some(0),
            pattern: Some(0),
            ..CONTEXT
        };
        let mut keeper = CursorKeeper::default();
        keeper.set(part, Some(0), &notes);
        let made_unique = SequenceContext {
            pattern: Some(1),
            ..part
        };
        assert_eq!(keeper.reconcile(made_unique, &notes), Reconciled::Reset);
        keeper.set(part, Some(0), &notes);
        let other_track = SequenceContext { track: 1, ..part };
        assert_eq!(keeper.reconcile(other_track, &notes), Reconciled::Unchanged);
        assert_eq!(keeper.index(other_track), None);
    }

    #[test]
    fn a_selection_is_followed_whole_or_falls_back_to_its_cursor_or_is_reset() {
        let high = note_at(72, 120, 120);
        let middle = note_at(71, 120, 240);
        let low = note_at(60, 0, 480);
        let mut keeper = CursorKeeper::default();
        keeper.set_selection(CONTEXT, Selection::of(1, [0, 1]), &[high, middle, low]);

        let re_sorted = [low, middle, high];
        assert_eq!(keeper.reconcile(CONTEXT, &re_sorted), Reconciled::Followed);
        assert_eq!(keeper.selection(CONTEXT).notes(), [1, 2]);
        assert_eq!(keeper.index(CONTEXT), Some(1));

        keeper.set_selection(CONTEXT, Selection::one(1).marking([2]), &re_sorted);
        assert_eq!(
            keeper.reconcile(CONTEXT, &[high, middle, low]),
            Reconciled::Followed
        );
        assert_eq!(
            keeper.selection(CONTEXT),
            &Selection::one(1).marking([0]),
            "a mark follows its note"
        );
        keeper.set_selection(CONTEXT, Selection::of(1, [1, 2]), &re_sorted);

        // A twin of a selected note that is not the cursor's: only the cursor's can be proved.
        let twinned = [low, middle, high, high];
        assert_eq!(keeper.reconcile(CONTEXT, &twinned), Reconciled::Narrowed);
        assert_eq!(keeper.selection(CONTEXT), &Selection::one(1));

        keeper.set_selection(CONTEXT, Selection::of(1, [1, 2]), &re_sorted);
        assert_eq!(keeper.reconcile(CONTEXT, &[low, high]), Reconciled::Reset);
        assert!(keeper.selection(CONTEXT).is_empty());
    }

    #[test]
    fn a_selection_is_only_ever_read_in_the_context_it_was_made_in() {
        let notes = vec![note_at(60, 0, 480), note_at(62, 480, 480)];
        let mut keeper = CursorKeeper::default();
        keeper.set_selection(CONTEXT, Selection::of(0, [0, 1]), &notes);
        let other_track = SequenceContext {
            track: 1,
            ..CONTEXT
        };
        assert!(keeper.selection(other_track).is_empty());
        assert_eq!(keeper.selection(CONTEXT).len(), 2);
        keeper.set_selection(CONTEXT, Selection::of(0, [0, 5]), &notes);
        assert!(
            keeper.selection(CONTEXT).is_empty(),
            "an index past the notes is a selection made for other notes"
        );
    }

    #[test]
    fn every_note_of_a_long_list_is_followed_through_a_re_sort_in_one_pass() {
        let before: Vec<Note> = (0..20_000u64)
            .map(|index| note_at((index % 100) as u8, index * 10, 5))
            .collect();
        let after: Vec<Note> = before.iter().rev().copied().collect();
        let every_index: Vec<usize> = (0..before.len()).collect();
        let found = follow_all(&before, &every_index, &after);
        assert!(
            found
                .iter()
                .enumerate()
                .all(|(index, now_at)| *now_at == Some(before.len() - 1 - index))
        );
    }
}
