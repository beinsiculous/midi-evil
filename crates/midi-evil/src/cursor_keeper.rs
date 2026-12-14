//! A cursor kept by whoever changes the list it points into. The items an editor walks — notes,
//! automation points — have no ids, and no comparison of the list before and after can tell an
//! item from its twin, so the editor's own edits set the cursor, undo restores it, a change of
//! what is edited clears it, and only a change nobody accounted for is followed by value, under
//! rules strict enough that it never lands on a different item. Each editor passes its two rules
//! in through its context: how an item is followed, and which change of context is said.

/// The two rules an editor's context gives its keeper.
pub trait CursorRules<Item>: Copy + PartialEq {
    /// Whether a cursor set in `from` that finds `to` shown was cleared by something other than
    /// the person's own choice, and so is said. A choice of another thing to edit clears it
    /// silently.
    fn change_is_a_reset(from: Self, to: Self) -> bool;

    /// Where the item at `index` in `before` is in `after`, after a change nobody accounted for;
    /// `None` when it cannot be told apart from another, and the cursor is cleared rather than
    /// land on a twin.
    fn follow(before: &[Item], index: usize, after: &[Item]) -> Option<usize>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cursor<Context> {
    context: Context,
    index: usize,
}

/// What reconciling the cursor with the items found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reconciled {
    Unchanged,
    Followed,
    /// The cursor was cleared by something other than the person's own selection.
    Reset,
}

/// The cursor and the items as the cursor last knew them.
#[derive(Debug)]
pub struct CursorKeeper<Item, Context> {
    cursor: Option<Cursor<Context>>,
    seen: Option<(Context, Vec<Item>)>,
}

impl<Item, Context> Default for CursorKeeper<Item, Context> {
    fn default() -> Self {
        Self {
            cursor: None,
            seen: None,
        }
    }
}

impl<Item: Clone + PartialEq, Context: CursorRules<Item>> CursorKeeper<Item, Context> {
    /// The cursor's index, only within the context it was set in.
    pub fn index(&self, context: Context) -> Option<usize> {
        self.cursor
            .filter(|cursor| cursor.context == context)
            .map(|cursor| cursor.index)
    }

    /// Sets the cursor after an edit the editor made itself, and takes the items as they now are.
    pub fn set(&mut self, context: Context, index: Option<usize>, items: &[Item]) {
        self.cursor = index
            .filter(|&index| index < items.len())
            .map(|index| Cursor { context, index });
        self.seen = Some((context, items.to_vec()));
    }

    /// The person chose another thing to edit: no cursor, and nothing to say.
    pub fn clear(&mut self) {
        self.cursor = None;
        self.seen = None;
    }

    /// Finds the cursor's item again after a change the editor did not make. Call it before the
    /// cursor's index is used in a frame; it is cheap when nothing changed.
    pub fn reconcile(&mut self, context: Context, items: &[Item]) -> Reconciled {
        let result = match (self.cursor, &self.seen) {
            (None, _) => Reconciled::Unchanged,
            (Some(cursor), _) if cursor.context != context => {
                self.cursor = None;
                if Context::change_is_a_reset(cursor.context, context) {
                    Reconciled::Reset
                } else {
                    Reconciled::Unchanged
                }
            }
            (Some(_), Some((seen_context, seen_items)))
                if *seen_context == context && seen_items.as_slice() == items =>
            {
                Reconciled::Unchanged
            }
            (Some(cursor), Some((seen_context, seen_items))) if *seen_context == context => {
                match Context::follow(seen_items, cursor.index, items) {
                    Some(index) => {
                        self.cursor = Some(Cursor { context, index });
                        Reconciled::Followed
                    }
                    None => {
                        self.cursor = None;
                        Reconciled::Reset
                    }
                }
            }
            (Some(cursor), _) if cursor.index < items.len() => Reconciled::Unchanged,
            (Some(_), _) => {
                self.cursor = None;
                Reconciled::Reset
            }
        };
        if self.seen.as_ref().is_none_or(|(seen_context, seen_items)| {
            *seen_context != context || seen_items.as_slice() != items
        }) {
            self.seen = Some((context, items.to_vec()));
        }
        result
    }
}
