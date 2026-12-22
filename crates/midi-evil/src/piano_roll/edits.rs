//! The roll's keyboard model and its edits. Every edit is a pure function of the notes, the
//! selection and the command, returning the new selection and what happened; keys, the toolbar's
//! buttons, the pointer and the inspector all call these, so the selection is never guessed after
//! an edit the roll made itself. There is no mode: every edit acts on the selection, and a
//! selection of one note is the cursor alone.

use eframe::egui;
use evil_project::Note;

pub use crate::key_help::ChordModifier;

pub const MAX_PITCH: u8 = 127;
pub const MIDDLE_C: u8 = 60;
pub const DEFAULT_NOTE_VELOCITY: u8 = 100;

/// One command of the roll's keyboard model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollCommand {
    Previous,
    Next,
    First,
    Last,
    PitchUp,
    PitchDown,
    OctaveUp,
    OctaveDown,
    Earlier,
    Later,
    Shorter,
    Longer,
    ExtendPrevious,
    ExtendNext,
    ExtendFirst,
    ExtendLast,
    SelectAll,
    Mark,
    Add,
    Delete,
    ClearSelection,
    ReadTransport,
}

impl RollCommand {
    pub const ALL: [Self; 22] = [
        Self::Previous,
        Self::Next,
        Self::First,
        Self::Last,
        Self::PitchUp,
        Self::PitchDown,
        Self::OctaveUp,
        Self::OctaveDown,
        Self::Earlier,
        Self::Later,
        Self::Shorter,
        Self::Longer,
        Self::ExtendPrevious,
        Self::ExtendNext,
        Self::ExtendFirst,
        Self::ExtendLast,
        Self::SelectAll,
        Self::Mark,
        Self::Add,
        Self::Delete,
        Self::ClearSelection,
        Self::ReadTransport,
    ];

    /// The one chord bound to this command: the key help and the key dispatch both read it.
    pub fn chord(self) -> (ChordModifier, egui::Key) {
        use ChordModifier::{Command, CommandShift, None, Shift};
        use egui::Key;
        match self {
            Self::Previous => (None, Key::ArrowLeft),
            Self::Next => (None, Key::ArrowRight),
            Self::First => (None, Key::Home),
            Self::Last => (None, Key::End),
            Self::PitchUp => (None, Key::ArrowUp),
            Self::PitchDown => (None, Key::ArrowDown),
            Self::OctaveUp => (Shift, Key::ArrowUp),
            Self::OctaveDown => (Shift, Key::ArrowDown),
            Self::Earlier => (Command, Key::ArrowLeft),
            Self::Later => (Command, Key::ArrowRight),
            Self::Shorter => (Shift, Key::ArrowLeft),
            Self::Longer => (Shift, Key::ArrowRight),
            // Shift with an arrow is taken by the lengths and the octaves, so a range is
            // extended with both modifiers.
            Self::ExtendPrevious => (CommandShift, Key::ArrowLeft),
            Self::ExtendNext => (CommandShift, Key::ArrowRight),
            Self::ExtendFirst => (CommandShift, Key::Home),
            Self::ExtendLast => (CommandShift, Key::End),
            Self::SelectAll => (Command, Key::A),
            // A plain letter neither the piano nor the pads take, as I is below.
            Self::Mark => (None, Key::M),
            Self::Add => (None, Key::Enter),
            Self::Delete => (None, Key::Delete),
            Self::ClearSelection => (None, Key::Escape),
            // The transport's position, asked for from inside the roll. A plain letter: no
            // browser keeps it, and I is not among the keys the piano or the pads take.
            Self::ReadTransport => (None, Key::I),
        }
    }

    /// The command a key press means, if the roll takes it. Modifiers must match exactly, so
    /// Right and Control+Right are never confused.
    pub fn from_key(key: egui::Key, modifiers: egui::Modifiers) -> Option<Self> {
        let modifier = ChordModifier::of_press(modifiers)?;
        Self::ALL
            .into_iter()
            .find(|command| command.chord() == (modifier, key))
    }

    /// The moves and nudges, which a held key repeats. Everything else acts on the first
    /// press only: a held Delete or Enter must not empty the roll or fill it.
    pub fn repeats_when_held(self) -> bool {
        matches!(
            self,
            Self::Previous
                | Self::Next
                | Self::PitchUp
                | Self::PitchDown
                | Self::OctaveUp
                | Self::OctaveDown
                | Self::Earlier
                | Self::Later
                | Self::Shorter
                | Self::Longer
                | Self::ExtendPrevious
                | Self::ExtendNext
        )
    }

    /// The commands that act on the selected notes: with nothing selected their buttons are
    /// disabled.
    pub fn needs_a_selection(self) -> bool {
        matches!(
            self,
            Self::Mark | Self::Earlier | Self::Later | Self::Shorter | Self::Longer | Self::Delete
        )
    }

    /// A chord a browser may give a meaning of its own outside the roll — select all, a text
    /// selection extended to the page's end: a page hands it to the application only while the
    /// roll has focus, since nothing else would answer it.
    pub fn held_only_while_focused(self) -> bool {
        self == Self::SelectAll || self.extends()
    }

    /// The commands that walk the cursor through the notes, extending the selection or not.
    fn walks(self) -> bool {
        matches!(self, Self::Previous | Self::Next | Self::First | Self::Last) || self.extends()
    }

    fn extends(self) -> bool {
        matches!(
            self,
            Self::ExtendPrevious | Self::ExtendNext | Self::ExtendFirst | Self::ExtendLast
        )
    }
}

/// What an edit did. Every outcome that changes no note has words of its own in `speech`,
/// because an unchanged name is not spoken again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Moved,
    Edited,
    Added,
    Deleted {
        count: usize,
    },
    AlreadyFirst,
    AlreadyLast,
    AlreadyHighest,
    AlreadyLowest,
    AlreadyAtStart,
    AlreadyAtEnd,
    AlreadyShortest,
    AlreadyLongest,
    AlreadyAllSelected,
    /// The selected notes stay selected while the cursor walks on.
    Marked {
        count: usize,
    },
    /// The cursor's note stays selected only until the cursor leaves it.
    Unmarked,
    NoRoom,
    /// A click on empty space while the pointer adds to the selection: it draws nothing.
    NoNoteDrawn,
    NoSelection,
    Empty,
    Cleared,
    SelectionReset,
    /// A change the roll did not make left only the cursor's note provably selected.
    SelectionNarrowed,
}

/// The grid the edits move on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditGrid {
    pub snap: u64,
    pub beat: u64,
    /// A shared pattern's length; every note must start inside it or the project cannot save.
    pub pattern_length: Option<u64>,
}

/// The notes an edit acts on, as indices into the notes. With one note it is what the cursor
/// alone was. Its constructors keep it whole: no note without a cursor, the cursor and the anchor
/// among the notes, the marked notes among them too, the notes ascending and without repeats.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    /// The note the roll's name reads and the arrows walk from.
    cursor: Option<usize>,
    /// Where a range extension began; the cursor's note when nothing extended.
    anchor: Option<usize>,
    notes: Vec<usize>,
    /// The notes that stay selected wherever the cursor walks, ascending: how the keys select
    /// notes that are not neighbours. The cursor's note is selected whether marked or not, so
    /// every edit still changes the note the roll's name reads.
    marked: Vec<usize>,
}

impl Selection {
    pub const fn none() -> Self {
        Self {
            cursor: None,
            anchor: None,
            notes: Vec::new(),
            marked: Vec::new(),
        }
    }

    pub fn one(index: usize) -> Self {
        Self::extended(index, index, [])
    }

    /// The cursor alone, or nothing.
    pub fn of_cursor(cursor: Option<usize>) -> Self {
        cursor.map_or_else(Self::none, Self::one)
    }

    /// Several notes with the cursor on one of them, which a later extension starts from.
    pub fn of(cursor: usize, notes: impl IntoIterator<Item = usize>) -> Self {
        Self::extended(cursor, cursor, notes)
    }

    /// Several notes reached by extending from the anchor to the cursor.
    pub fn extended(anchor: usize, cursor: usize, notes: impl IntoIterator<Item = usize>) -> Self {
        let mut notes: Vec<usize> = notes.into_iter().chain([anchor, cursor]).collect();
        notes.sort_unstable();
        notes.dedup();
        Self {
            cursor: Some(cursor),
            anchor: Some(anchor),
            notes,
            marked: Vec::new(),
        }
    }

    /// The same selection with these notes marked, each of which joins it.
    pub fn marking(mut self, marked: impl IntoIterator<Item = usize>) -> Self {
        let mut marked: Vec<usize> = marked.into_iter().collect();
        marked.sort_unstable();
        marked.dedup();
        self.notes.extend_from_slice(&marked);
        self.notes.sort_unstable();
        self.notes.dedup();
        self.marked = marked;
        self
    }

    pub fn cursor(&self) -> Option<usize> {
        self.cursor
    }

    pub fn anchor(&self) -> Option<usize> {
        self.anchor
    }

    /// Every selected note, ascending.
    pub fn notes(&self) -> &[usize] {
        &self.notes
    }

    /// The same notes and marks with the cursor on this note, which joins them, and a later
    /// extension starting from it: what the pointer's gestures leave.
    fn with_cursor(&self, cursor: usize) -> Self {
        Self::of(cursor, self.notes.iter().copied()).marking(self.marked.iter().copied())
    }

    /// Every marked note, ascending.
    pub fn marked(&self) -> &[usize] {
        &self.marked
    }

    /// Whether the cursor's note is marked.
    pub fn marks_the_cursor(&self) -> bool {
        self.cursor
            .is_some_and(|cursor| self.marked.binary_search(&cursor).is_ok())
    }

    pub fn len(&self) -> usize {
        self.notes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.notes.is_empty()
    }

    pub fn holds(&self, index: usize) -> bool {
        self.notes.binary_search(&index).is_ok()
    }

    /// The selection when every index names a note, and none when one does not: an index out of
    /// range is a selection made for other notes.
    pub fn within(self, note_count: usize) -> Self {
        if self.notes.last().is_some_and(|&last| last >= note_count) {
            Self::none()
        } else {
            self
        }
    }
}

/// The new selection, of indices into the notes as they are after the edit, and what happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edited {
    pub selection: Selection,
    pub outcome: Outcome,
}

impl Edited {
    /// An edit that leaves one note selected, or none.
    pub fn new(cursor: Option<usize>, outcome: Outcome) -> Self {
        Self::selecting(Selection::of_cursor(cursor), outcome)
    }

    fn selecting(selection: Selection, outcome: Outcome) -> Self {
        Self { selection, outcome }
    }

    pub fn cursor(&self) -> Option<usize> {
        self.selection.cursor()
    }
}

/// Note indices in the order the cursor walks them: by start, then pitch, then index.
pub fn walk_order(notes: &[Note]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..notes.len()).collect();
    order.sort_by_key(|&index| (notes[index].start_tick, notes[index].pitch, index));
    order
}

/// Applies one command to the selection. A selection out of range is treated as none. Clearing
/// the selection and reading the transport change no note and are the caller's to announce.
pub fn apply(
    notes: &mut Vec<Note>,
    selection: &Selection,
    command: RollCommand,
    grid: EditGrid,
) -> Edited {
    let selection = selection.clone().within(notes.len());
    match command {
        RollCommand::ClearSelection => {
            let outcome = if selection.is_empty() {
                Outcome::NoSelection
            } else {
                Outcome::Cleared
            };
            return Edited::new(None, outcome);
        }
        RollCommand::ReadTransport => return Edited::selecting(selection, Outcome::Moved),
        RollCommand::Add => return add_after(notes, selection, grid),
        RollCommand::Mark => return mark(selection),
        _ => {}
    }
    if notes.is_empty() {
        return Edited::new(None, Outcome::Empty);
    }
    let order = walk_order(notes);
    if command == RollCommand::SelectAll {
        return select_all(notes.len(), &order, selection);
    }
    let place_of = |index: usize| order.iter().position(|&walked| walked == index);
    let place = selection.cursor().and_then(place_of);
    if command.walks() {
        let target = match walk(command, place, order.len() - 1) {
            Ok(target) => target,
            Err(refusal) => return Edited::selecting(selection, refusal),
        };
        let marked = selection.marked().to_vec();
        // An extension with nothing to extend from is the plain move.
        let anchor = selection
            .anchor()
            .and_then(place_of)
            .filter(|_| command.extends() && place.is_some());
        let selection = match anchor {
            Some(anchor) => Selection::extended(
                order[anchor],
                order[target],
                order[anchor.min(target)..=anchor.max(target)]
                    .iter()
                    .copied(),
            ),
            None => Selection::one(order[target]),
        };
        return Edited::selecting(selection.marking(marked), Outcome::Moved);
    }
    let Some(place) = place else {
        return Edited::new(None, Outcome::NoSelection);
    };
    if command == RollCommand::Delete {
        return delete_selection(notes, &order, place, &selection);
    }
    let outcome = edit_selection(notes, selection.notes(), command, grid);
    Edited::selecting(selection, outcome)
}

/// Where a walking command takes the cursor, as a place in walk order, or the refusal at the
/// walk's end. With no cursor, a move forwards starts at the first note and one backwards at the
/// last.
fn walk(command: RollCommand, place: Option<usize>, last_place: usize) -> Result<usize, Outcome> {
    use RollCommand::{
        ExtendFirst, ExtendLast, ExtendNext, ExtendPrevious, First, Last, Next, Previous,
    };
    match (command, place) {
        (Next | ExtendNext | First | ExtendFirst, None) => Ok(0),
        (_, None) => Ok(last_place),
        (Next | ExtendNext, Some(place)) if place < last_place => Ok(place + 1),
        (Next | ExtendNext | Last | ExtendLast, Some(place)) if place == last_place => {
            Err(Outcome::AlreadyLast)
        }
        (Last | ExtendLast, Some(_)) => Ok(last_place),
        (Previous | ExtendPrevious | First | ExtendFirst, Some(0)) => Err(Outcome::AlreadyFirst),
        (Previous | ExtendPrevious, Some(place)) => Ok(place - 1),
        (_, Some(_)) => Ok(0),
    }
}

/// Marks every selected note, or, when all of them are marked already, takes the mark off the
/// cursor's. Marking the whole selection is what lets a run be extended, marked and left for
/// another run.
fn mark(selection: Selection) -> Edited {
    let Some(cursor) = selection.cursor() else {
        return Edited::new(None, Outcome::NoSelection);
    };
    if selection.marked() == selection.notes() {
        let still_marked: Vec<usize> = selection
            .marked()
            .iter()
            .copied()
            .filter(|&index| index != cursor)
            .collect();
        return Edited::selecting(selection.marking(still_marked), Outcome::Unmarked);
    }
    let count = selection.len();
    let every_note = selection.notes().to_vec();
    Edited::selecting(selection.marking(every_note), Outcome::Marked { count })
}

/// Every note selected; the cursor stays where it is, or goes to the first note of the walk.
fn select_all(note_count: usize, order: &[usize], selection: Selection) -> Edited {
    if selection.len() == note_count {
        return Edited::selecting(selection, Outcome::AlreadyAllSelected);
    }
    let cursor = selection.cursor().unwrap_or(order[0]);
    Edited::selecting(Selection::of(cursor, 0..note_count), Outcome::Moved)
}

/// Removes every selected note; the cursor goes to the first surviving note after its own place
/// in walk order, else the last one before it, else nowhere.
fn delete_selection(
    notes: &mut Vec<Note>,
    order: &[usize],
    place: usize,
    selection: &Selection,
) -> Edited {
    let survives = |index: &&usize| !selection.holds(**index);
    let neighbour = order[place + 1..]
        .iter()
        .find(survives)
        .or_else(|| order[..place].iter().rev().find(survives))
        .map(|&survivor| {
            let removed_before = selection.notes().partition_point(|&index| index < survivor);
            survivor - removed_before
        });
    let mut index = 0;
    notes.retain(|_| {
        let kept = !selection.holds(index);
        index += 1;
        kept
    });
    Edited::new(
        neighbour,
        Outcome::Deleted {
            count: selection.len(),
        },
    )
}

/// A one-beat note after the cursor's note at its pitch, or middle C at tick 0 with no cursor.
fn add_after(notes: &mut Vec<Note>, selection: Selection, grid: EditGrid) -> Edited {
    let end_of_the_cursors_note = match selection.cursor() {
        Some(index) => {
            let after = notes[index];
            after
                .start_tick
                .checked_add(after.duration_ticks)
                .map(|end| (after.pitch, end))
        }
        None => Some((MIDDLE_C, 0)),
    };
    let added = end_of_the_cursors_note
        .and_then(|(pitch, start_tick)| insert(notes, pitch, start_tick, grid.beat, grid));
    match added {
        Some(index) => Edited::new(Some(index), Outcome::Added),
        None => Edited::selecting(selection, Outcome::NoRoom),
    }
}

/// A one-beat note where the pointer clicked, kept inside a shared pattern.
pub fn add_at(notes: &mut Vec<Note>, pitch: u8, start_tick: u64, grid: EditGrid) -> Edited {
    let start_tick = start_tick.min(latest_start(grid, grid.beat));
    match insert(notes, pitch.min(MAX_PITCH), start_tick, grid.beat, grid) {
        Some(index) => Edited::new(Some(index), Outcome::Added),
        None => Edited::new(None, Outcome::NoRoom),
    }
}

fn insert(
    notes: &mut Vec<Note>,
    pitch: u8,
    start_tick: u64,
    duration_ticks: u64,
    grid: EditGrid,
) -> Option<usize> {
    let beyond_pattern = grid
        .pattern_length
        .is_some_and(|length| start_tick >= length);
    if beyond_pattern || start_tick.checked_add(duration_ticks).is_none() {
        return None;
    }
    notes.push(Note {
        pitch,
        velocity: DEFAULT_NOTE_VELOCITY,
        start_tick,
        duration_ticks,
    });
    Some(notes.len() - 1)
}

/// The pointer selecting a note, or clicking empty space with nothing to add.
pub fn select(notes: &[Note], index: Option<usize>) -> Edited {
    Edited::new(index.filter(|&index| index < notes.len()), Outcome::Moved)
}

/// The pointer pressing on a note to drag it. A note already selected takes the cursor and the
/// selection stays, so the drag moves all of it; another note joins the selection when the
/// pointer is adding, and is the whole selection when it is not.
pub fn grab(notes: &[Note], selection: &Selection, index: usize, adding: bool) -> Edited {
    if index >= notes.len() {
        return Edited::new(None, Outcome::Moved);
    }
    let selection = selection.clone().within(notes.len());
    let kept = selection.holds(index) || adding;
    let grabbed = if kept {
        selection.with_cursor(index)
    } else {
        Selection::one(index)
    };
    Edited::selecting(grabbed, Outcome::Moved)
}

/// The pointer clicking a note while it adds to the selection: a note outside the selection
/// joins it and takes the cursor; a note inside leaves it, and when that was the cursor's the
/// cursor goes to the first note left in walk order.
pub fn toggle(notes: &[Note], selection: &Selection, index: usize) -> Edited {
    let selection = selection.clone().within(notes.len());
    if index >= notes.len() {
        return Edited::selecting(selection, Outcome::Moved);
    }
    if !selection.holds(index) {
        return Edited::selecting(selection.with_cursor(index), Outcome::Moved);
    }
    let left: Vec<usize> = selection
        .notes()
        .iter()
        .copied()
        .filter(|&held| held != index)
        .collect();
    let still_held = |held: &usize| *held != index;
    let Some(cursor) = selection
        .cursor()
        .filter(still_held)
        .or_else(|| first_in_walk_order(notes, &left))
    else {
        return Edited::new(None, Outcome::Moved);
    };
    let anchor = selection.anchor().filter(still_held).unwrap_or(cursor);
    let marked = selection
        .marked()
        .iter()
        .copied()
        .filter(|&held| held != index);
    let toggled = Selection::extended(anchor, cursor, left).marking(marked);
    Edited::selecting(toggled, Outcome::Moved)
}

/// The pointer releasing a rectangle dragged over the notes it touched: they are the selection,
/// or join it when the pointer is adding. The cursor stays on its note when that is still
/// selected, and goes to the first selected note in walk order when it is not.
pub fn select_touched(
    notes: &[Note],
    selection: &Selection,
    touched: &[usize],
    adding: bool,
) -> Edited {
    let selection = selection.clone().within(notes.len());
    let mut selected: Vec<usize> = touched
        .iter()
        .copied()
        .filter(|&index| index < notes.len())
        .collect();
    if adding {
        selected.extend_from_slice(selection.notes());
    }
    let Some(cursor) = selection
        .cursor()
        .filter(|cursor| selected.contains(cursor))
        .or_else(|| first_in_walk_order(notes, &selected))
    else {
        return Edited::new(None, Outcome::Moved);
    };
    let marked = selection.marked().iter().copied().filter(|_| adding);
    let touching = Selection::of(cursor, selected).marking(marked);
    Edited::selecting(touching, Outcome::Moved)
}

fn first_in_walk_order(notes: &[Note], indices: &[usize]) -> Option<usize> {
    indices
        .iter()
        .copied()
        .min_by_key(|&index| (notes[index].start_tick, notes[index].pitch, index))
}

/// The pointer dragging a note to a pitch and a snapped start. A note selected with others
/// takes them along, each keeping its place against it: in pitch as far as every one of them
/// has room for, and in time to the snap nearest the pointer that every one of them can follow
/// it to, so notes that were on the grid stay on it. A note dragged alone goes as far as its
/// own limit.
pub fn move_selection_to(
    notes: &mut [Note],
    selection: &Selection,
    grabbed: usize,
    pitch: u8,
    start_tick: u64,
    grid: EditGrid,
) -> Edited {
    let Some(note) = notes.get(grabbed).copied() else {
        return Edited::new(None, Outcome::NoSelection);
    };
    let pitch = pitch.min(MAX_PITCH);
    let selection = selection.clone().within(notes.len());
    if selection.len() < 2 || !selection.holds(grabbed) {
        let start_tick = start_tick.min(latest_start(grid, note.duration_ticks));
        if note.pitch == pitch && note.start_tick == start_tick {
            return Edited::new(Some(grabbed), Outcome::Moved);
        }
        notes[grabbed].pitch = pitch;
        notes[grabbed].start_tick = start_tick;
        return Edited::new(Some(grabbed), Outcome::Edited);
    }
    let moved = selection.with_cursor(grabbed);
    let room = |of: &dyn Fn(&Note) -> u64| {
        selection
            .notes()
            .iter()
            .map(|&index| of(&notes[index]))
            .min()
            .unwrap_or(0)
    };
    let snap = grid.snap.max(1);
    let later = start_tick >= note.start_tick;
    let ticks = if later {
        whole_snaps_within(
            start_tick - note.start_tick,
            room(&|note| latest_start(grid, note.duration_ticks).saturating_sub(note.start_tick)),
            snap,
        )
    } else {
        whole_snaps_within(
            note.start_tick - start_tick,
            room(&|note| note.start_tick),
            snap,
        )
    };
    let higher = pitch >= note.pitch;
    let semitones = if higher {
        u64::from(pitch - note.pitch).min(room(&|note| u64::from(MAX_PITCH - note.pitch)))
    } else {
        u64::from(note.pitch - pitch).min(room(&|note| u64::from(note.pitch)))
    } as u8;
    if ticks == 0 && semitones == 0 {
        return Edited::selecting(moved, Outcome::Moved);
    }
    for &index in selection.notes() {
        let note = &mut notes[index];
        if later {
            note.start_tick += ticks;
        } else {
            note.start_tick -= ticks;
        }
        if higher {
            note.pitch += semitones;
        } else {
            note.pitch -= semitones;
        }
    }
    Edited::selecting(moved, Outcome::Edited)
}

/// The distance wanted when there is room for it, and otherwise the distance less the fewest
/// whole snaps that bring it inside the room.
fn whole_snaps_within(wanted: u64, room: u64, snap: u64) -> u64 {
    if wanted <= room {
        return wanted;
    }
    let back = (wanted - room).div_ceil(snap).saturating_mul(snap);
    wanted.saturating_sub(back)
}

/// The pointer dragging a note's end to a snapped tick; never shorter than one snap. A note
/// selected with others takes them along: every one changes by the same amount, the nearest to
/// the pointer, in whole snaps, that leaves none of them shorter than a snap.
pub fn resize_selection_to(
    notes: &mut [Note],
    selection: &Selection,
    grabbed: usize,
    end_tick: u64,
    grid: EditGrid,
) -> Edited {
    let Some(note) = notes.get(grabbed).copied() else {
        return Edited::new(None, Outcome::NoSelection);
    };
    let snap = grid.snap.max(1);
    let duration = end_tick.saturating_sub(note.start_tick).max(snap);
    let selection = selection.clone().within(notes.len());
    let resized = if selection.holds(grabbed) {
        selection.with_cursor(grabbed)
    } else {
        Selection::one(grabbed)
    };
    let room = |of: &dyn Fn(&Note) -> u64| {
        resized
            .notes()
            .iter()
            .map(|&index| of(&notes[index]))
            .min()
            .unwrap_or(0)
    };
    let longer = duration >= note.duration_ticks;
    let ticks = if longer {
        whole_snaps_within(
            duration - note.duration_ticks,
            room(&|note| (u64::MAX - note.start_tick).saturating_sub(note.duration_ticks)),
            snap,
        )
    } else {
        whole_snaps_within(
            note.duration_ticks - duration,
            room(&|note| note.duration_ticks.saturating_sub(snap)),
            snap,
        )
    };
    if ticks == 0 {
        return Edited::selecting(resized, Outcome::Moved);
    }
    for &index in resized.notes() {
        let note = &mut notes[index];
        if longer {
            note.duration_ticks += ticks;
        } else {
            note.duration_ticks -= ticks;
        }
    }
    Edited::selecting(resized, Outcome::Edited)
}

/// The last start a note may have: the pattern's last snap, or where its end would overflow.
fn latest_start(grid: EditGrid, duration_ticks: u64) -> u64 {
    let snap = grid.snap.max(1);
    match grid.pattern_length {
        Some(length) => (length.saturating_sub(1) / snap) * snap,
        None => u64::MAX - duration_ticks,
    }
}

/// Moves, transposes or resizes the selected notes as one, so they keep their places against
/// each other and the cursor's note changes whenever any does — the roll's name, which reads it,
/// always says an edit happened. One note stops at a limit, taking what is left of the step.
/// Several take the whole step or none of it: a shortened step would transpose a chord by less
/// than the octave asked for, or push notes that were on the grid off it.
fn edit_selection(
    notes: &mut [Note],
    selected: &[usize],
    command: RollCommand,
    grid: EditGrid,
) -> Outcome {
    let snap = grid.snap.max(1);
    let room_for_all = |room: &dyn Fn(&Note) -> u64| {
        selected
            .iter()
            .map(|&index| room(&notes[index]))
            .min()
            .unwrap_or(0)
    };
    let octave = matches!(command, RollCommand::OctaveUp | RollCommand::OctaveDown);
    let semitones = if octave { 12 } else { 1 };
    let (wanted, room, refusal): (u64, u64, Outcome) = match command {
        RollCommand::PitchUp | RollCommand::OctaveUp => (
            semitones,
            room_for_all(&|note| u64::from(MAX_PITCH - note.pitch)),
            Outcome::AlreadyHighest,
        ),
        RollCommand::PitchDown | RollCommand::OctaveDown => (
            semitones,
            room_for_all(&|note| u64::from(note.pitch)),
            Outcome::AlreadyLowest,
        ),
        RollCommand::Earlier => (
            snap,
            room_for_all(&|note| note.start_tick),
            Outcome::AlreadyAtStart,
        ),
        RollCommand::Later => (
            snap,
            room_for_all(&|note| {
                latest_start(grid, note.duration_ticks).saturating_sub(note.start_tick)
            }),
            Outcome::AlreadyAtEnd,
        ),
        RollCommand::Shorter => (
            snap,
            room_for_all(&|note| note.duration_ticks.saturating_sub(snap)),
            Outcome::AlreadyShortest,
        ),
        // Only the end of the tick range stands in the way, and no note takes part of a snap.
        RollCommand::Longer => (
            snap,
            room_for_all(&|note| {
                let longest = u64::MAX - note.start_tick;
                let room = longest.saturating_sub(note.duration_ticks);
                if room >= snap { snap } else { 0 }
            }),
            Outcome::AlreadyLongest,
        ),
        _ => return Outcome::Moved,
    };
    let step = wanted.min(room);
    if step == 0 || (selected.len() > 1 && step < wanted) {
        return refusal;
    }
    for &index in selected {
        let note = &mut notes[index];
        match command {
            RollCommand::PitchUp | RollCommand::OctaveUp => note.pitch += step as u8,
            RollCommand::PitchDown | RollCommand::OctaveDown => note.pitch -= step as u8,
            RollCommand::Earlier => note.start_tick -= step,
            RollCommand::Later => note.start_tick += step,
            RollCommand::Shorter => note.duration_ticks -= step,
            _ => note.duration_ticks += step,
        }
    }
    Outcome::Edited
}

#[cfg(test)]
mod tests;
