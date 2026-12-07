//! The files the page holds for the application, each a `Blob` under a number — a file a person
//! picked, which is one, or a file the render worker made — from the moment it is held until the
//! application lets it go. A file's bytes stay the browser's: the application asks for a picked
//! file's only when it means to use them, and never for a made file's, which is written or
//! downloaded as the `Blob` it is.
//!
//! Three things hold a `Blob` beside the table, each with a reference of its own that it lets go
//! when it is done, and each counted with the table for the gate: a made file's answer not yet
//! read, which its job holds, a write from the moment its body is given until it settles, and the
//! last download, which
//! the page keeps with its object URL until the next is handed over or the page is left, since a
//! browser may copy a `Blob` to download it and says nothing when it has.
//!
//! A zip's `Blob` is backed by a file of the private file system, which each of these holds
//! beside it: the file is removed when the last of them lets go.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use web_sys::Blob;

use crate::made_zips::PrivateZip;

/// A held `Blob`, and the private file a zip's is backed by.
struct Held {
    blob: Blob,
    zip: Option<Rc<PrivateZip>>,
}

thread_local! {
    static HELD: RefCell<HashMap<u64, Held>> = RefCell::new(HashMap::new());
    static NEXT_NUMBER: Cell<u64> = const { Cell::new(1) };
    /// Answers not yet read and writes not yet settled, each holding its own `Blob`.
    static OUTLIVING: Cell<usize> = const { Cell::new(0) };
    /// The last `Blob` handed to the browser to download, and its object URL.
    static LAST_DOWNLOAD: RefCell<Option<(Blob, String)>> = const { RefCell::new(None) };
}

/// Holds `blob` and gives the number it is held by; numbers are never reused.
pub fn hold(blob: Blob) -> u64 {
    hold_with(blob, None)
}

/// Holds a zip's `blob` with the private file it is backed by.
pub fn hold_zip(blob: Blob, zip: Rc<PrivateZip>) -> u64 {
    hold_with(blob, Some(zip))
}

fn hold_with(blob: Blob, zip: Option<Rc<PrivateZip>>) -> u64 {
    let number = NEXT_NUMBER.with(|next| next.replace(next.get() + 1));
    HELD.with(|held| held.borrow_mut().insert(number, Held { blob, zip }));
    number
}

/// The file held under `number`, still held; none when it was let go.
pub fn get(number: u64) -> Option<Blob> {
    HELD.with(|held| held.borrow().get(&number).map(|held| held.blob.clone()))
}

/// The file held under `number` as something that outlives the table's letting go of it.
pub fn outliving(number: u64) -> Option<Outliving> {
    HELD.with(|held| {
        held.borrow().get(&number).map(|held| Outliving {
            blob: held.blob.clone(),
            zip: held.zip.clone(),
        })
    })
    .inspect(|_| OUTLIVING.with(|count| count.set(count.get() + 1)))
}

/// Lets go of the file held under `number`, if it is still held.
pub fn let_go(number: u64) {
    HELD.with(|held| held.borrow_mut().remove(&number));
}

/// A `Blob` kept outside the table — an answer not yet read, a write not yet settled — and
/// counted while it is; with a zip's private file, which it keeps from removal.
pub struct Outliving {
    blob: Blob,
    zip: Option<Rc<PrivateZip>>,
}

impl Outliving {
    pub fn new(blob: Blob) -> Self {
        OUTLIVING.with(|count| count.set(count.get() + 1));
        Self { blob, zip: None }
    }

    pub fn blob(&self) -> &Blob {
        &self.blob
    }

    pub fn zip(&self) -> Option<&Rc<PrivateZip>> {
        self.zip.as_ref()
    }
}

impl Drop for Outliving {
    fn drop(&mut self) {
        OUTLIVING.with(|count| count.set(count.get().saturating_sub(1)));
    }
}

/// An object URL of `blob` to hand to the browser, kept as the last download: the one before is
/// revoked and let go now.
pub fn keep_for_download(blob: &Blob) -> Result<String, wasm_bindgen::JsValue> {
    let url = web_sys::Url::create_object_url_with_blob(blob)?;
    let earlier = LAST_DOWNLOAD.with(|last| last.replace(Some((blob.clone(), url.clone()))));
    if let Some((_, earlier_url)) = earlier {
        let _ = web_sys::Url::revoke_object_url(&earlier_url);
    }
    Ok(url)
}

/// Lets go of the last download, as the page is left.
pub fn let_go_of_the_last_download() {
    if let Some((_, url)) = LAST_DOWNLOAD.with(|last| last.borrow_mut().take()) {
        let _ = web_sys::Url::revoke_object_url(&url);
    }
}

/// Every `Blob` of the table but the one numbered `number`, with its size.
#[cfg(feature = "gate")]
pub fn all_but(number: u64) -> Vec<(Blob, u64)> {
    HELD.with(|held| {
        held.borrow()
            .iter()
            .filter(|(held_number, _)| **held_number != number)
            .map(|(_, held)| (held.blob.clone(), held.blob.size() as u64))
            .collect()
    })
}

/// How many `Blob`s the page holds: the table's, the answers' and writes', and the last download.
#[cfg(feature = "gate")]
pub fn count() -> usize {
    HELD.with(|held| held.borrow().len())
        + OUTLIVING.with(Cell::get)
        + LAST_DOWNLOAD.with(|last| usize::from(last.borrow().is_some()))
}
