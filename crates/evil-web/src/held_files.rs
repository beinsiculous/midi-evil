//! The files a person chose that the page holds for the application, each under a number, from the
//! moment it is picked until the application lets it go. A file's bytes stay the browser's: the
//! application asks for them only when it means to use them.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use web_sys::File;

thread_local! {
    static HELD: RefCell<HashMap<u64, File>> = RefCell::new(HashMap::new());
    static NEXT_NUMBER: Cell<u64> = const { Cell::new(1) };
}

/// Holds `file` and gives the number it is held by; numbers are never reused.
pub fn hold(file: File) -> u64 {
    let number = NEXT_NUMBER.with(|next| next.replace(next.get() + 1));
    HELD.with(|held| held.borrow_mut().insert(number, file));
    number
}

/// The file held under `number`, still held; none when it was let go.
pub fn get(number: u64) -> Option<File> {
    HELD.with(|held| held.borrow().get(&number).cloned())
}

/// Lets go of the file held under `number`, if it is still held.
pub fn let_go(number: u64) {
    HELD.with(|held| held.borrow_mut().remove(&number));
}

/// How many files are held.
#[cfg(feature = "gate")]
pub fn count() -> usize {
    HELD.with(|held| held.borrow().len())
}
