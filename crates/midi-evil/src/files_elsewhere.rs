//! Where a document's files are chosen, read and written when the application has no file system
//! of its own: a seam the application is handed where it is made, beside its sound, its MIDI, its
//! dialogs and its renders. In the browser the page holds the files a person chose and writes or
//! downloads what the application gives it; the library names no browser API. The desktop is
//! handed `()`, which is never asked: its file commands go on through `Dialogs` and paths.
//!
//! Everything here answers later. A pick, a read and a save are each begun and then asked once a
//! frame for an answer, as a render's handle is, and the front end wakes the application whenever
//! one of them settles. A pick that never answers is an ordinary state: a browser may never say a
//! chooser was closed.
//!
//! The seam is shaped around files the front end holds, not bytes the application holds: a pick
//! answers with a held file — a number, a name and a size — and the application asks for its bytes
//! only when it means to use them.

pub use crate::file_names::{PROJECT_KINDS, project_file_name};

/// The most bytes of a project the browser opens: the largest measured size whose open, in the
/// slower of the two browsers, keeps its longest frame within half a second and its memory well
/// within the page's. A project is refused by its reported size before it is read, and a read
/// asks for one byte more, so a file that grew is refused too.
pub const OPEN_LIMIT_BYTES: u64 = 19 * 1_048_576;

/// Chooses, reads and writes files elsewhere.
pub trait FilesElsewhere {
    /// Begins one pick of one file whose extension is among `kinds`. Dropping the handle ends the
    /// pick: a file chosen afterwards goes nowhere.
    fn pick(&mut self, kinds: &[&str]) -> Box<dyn PickHandle>;

    /// Begins reading at most `at_most` bytes of `file`, from its start.
    fn read(&mut self, file: &HeldFile, at_most: u64) -> Box<dyn ReadHandle>;

    /// Lets go of a file the front end holds; asked of a file it no longer holds, does nothing.
    fn let_go(&mut self, file: HeldFile);

    /// Begins a save to `to`, offering `name` where a place is asked for or a download made.
    fn save(&mut self, to: SaveTo, name: &str) -> Box<dyn SaveHandle>;

    /// Drops the front end's entry for a place and nothing else: it never aborts or closes a write
    /// that is open on it. Asked twice, or of a place it never gave, it does nothing.
    fn forget(&mut self, place: SavePlace);

    /// How this front end saves, asked once, for the words of the help.
    fn saves_by(&self) -> SavesBy;
}

/// A file the front end holds for the application: the number it keeps it under, its name and
/// its size in bytes as the browser reported it when it was picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldFile {
    pub number: u64,
    pub name: String,
    pub size: u64,
}

/// How a pick ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    Picked(HeldFile),
    Cancelled,
}

/// One pick begun.
pub trait PickHandle {
    /// Nothing yet, then once what was chosen.
    fn answer(&mut self) -> Option<Picked>;
}

/// How a read ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadAnswer {
    Read(Vec<u8>),
    /// The browser's own words; the application makes the sentence.
    Failed(String),
}

/// One read begun. Dropping it ends it: an answer that arrives afterwards goes nowhere.
pub trait ReadHandle {
    /// Nothing yet, then once what was read.
    fn answer(&mut self) -> Option<ReadAnswer>;
}

/// A place the front end gave with a write's answer, kept so the next save writes there.
/// Numbers are never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SavePlace(pub u64);

/// Where a save goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveTo {
    /// A place is asked for — Save As, or a first Save — or the file is downloaded.
    Ask,
    /// The place an earlier write went to.
    Kept(SavePlace),
}

/// What a save handle asks of the application before it writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveWants {
    /// The place is known: the body, now. `name` is the file's as the browser reports it.
    Body { name: String },
    /// The kept place's file is not as the last write left it, or could not be looked at. The
    /// application answers with `replace`, or drops the handle.
    Changed { name: String },
    /// The chosen file is one an abandoned write is still writing.
    SameAsAbandoned { name: String },
}

/// What is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveBody {
    Bytes(Vec<u8>),
}

/// How a save ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveAnswer {
    /// The write closed.
    Written {
        place: SavePlace,
        name: String,
    },
    /// Handed to the browser to download, which says no more. `picker_refused` is set on the
    /// save whose picker refused to open for a reason that was not the person's, which turned it
    /// and the rest of the visit to downloads.
    Downloaded {
        name: String,
        picker_refused: bool,
    },
    Cancelled,
    /// The picker refused the name offered; having spent the gesture, it cannot be asked again.
    NameRefused,
    /// The browser's own words.
    Failed(String),
}

/// One save begun. It ends one of three ways: it answers; it is dropped before its body was
/// given, and the front end lets everything go; or it is abandoned after.
pub trait SaveHandle {
    /// Nothing yet, then once what the save needs before it writes.
    fn wants(&mut self) -> Option<SaveWants>;

    /// Nothing yet, then once the name of the file a person chose for a place asked for, while
    /// the front end makes sure no abandoned write is still writing it: from then on the save
    /// waits on the machine alone.
    fn chosen(&mut self) -> Option<String>;

    /// The body to write, once it is wanted.
    fn give(&mut self, body: SaveBody);

    /// Writes over a kept file that has changed; the body is given next.
    fn replace(&mut self);

    /// Nothing yet, then once how the save ended.
    fn answer(&mut self) -> Option<SaveAnswer>;

    /// Asks the browser to abort the write, lets go of the place, and gives back what to ask
    /// whether the write landed all the same: a close already begun cannot be recalled.
    fn abandon(self: Box<Self>) -> Box<dyn AbandonedWrite>;
}

/// A write the application gave up on, kept until it settles.
pub trait AbandonedWrite {
    /// Nothing yet, then once whether the file was written after all.
    fn settled(&mut self) -> Option<bool>;
}

/// How a front end saves a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavesBy {
    /// Into a file a person chose, which is kept for the visit.
    Writing,
    /// As a download, after which the application asks whether it was kept.
    Downloading,
    /// After a picker refused to open: a file already chosen is still written where it is, and a
    /// new one is downloaded.
    DownloadingNewFiles,
}

/// What a kept place's file was when its last write closed, or is now: its modification time,
/// in milliseconds since the epoch, and its size in bytes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FileStamp {
    pub modified_milliseconds: f64,
    pub size: u64,
}

/// Whether a kept file is as its last write left it, so that writing over it loses nothing
/// someone else put there. Anything not known — the stamp could not be recorded when the write
/// closed, or the file cannot be looked at now — is a change, since what the file holds is not
/// known.
pub fn unchanged_since_written(recorded: Option<FileStamp>, seen: Option<FileStamp>) -> bool {
    matches!((recorded, seen), (Some(recorded), Some(seen)) if recorded == seen)
}

/// Saves nothing: what a build is handed that keeps its files on a file system of its own.
/// Nothing is ever asked of it; were it asked, every pick and save would be cancelled and every
/// read fail.
impl FilesElsewhere for () {
    fn pick(&mut self, _kinds: &[&str]) -> Box<dyn PickHandle> {
        Box::new(Settled(Some(Picked::Cancelled)))
    }

    fn read(&mut self, _file: &HeldFile, _at_most: u64) -> Box<dyn ReadHandle> {
        Box::new(Settled(Some(ReadAnswer::Failed(
            "there is no file to read".to_owned(),
        ))))
    }

    fn let_go(&mut self, _file: HeldFile) {}

    fn save(&mut self, _to: SaveTo, _name: &str) -> Box<dyn SaveHandle> {
        Box::new(NoSave)
    }

    fn forget(&mut self, _place: SavePlace) {}

    fn saves_by(&self) -> SavesBy {
        SavesBy::Downloading
    }
}

/// An answer had before it was asked for.
struct Settled<Answer>(Option<Answer>);

impl PickHandle for Settled<Picked> {
    fn answer(&mut self) -> Option<Picked> {
        self.0.take()
    }
}

impl ReadHandle for Settled<ReadAnswer> {
    fn answer(&mut self) -> Option<ReadAnswer> {
        self.0.take()
    }
}

/// A save that is cancelled before it asks for anything.
struct NoSave;

impl SaveHandle for NoSave {
    fn wants(&mut self) -> Option<SaveWants> {
        None
    }

    fn chosen(&mut self) -> Option<String> {
        None
    }

    fn give(&mut self, _body: SaveBody) {}

    fn replace(&mut self) {}

    fn answer(&mut self) -> Option<SaveAnswer> {
        Some(SaveAnswer::Cancelled)
    }

    fn abandon(self: Box<Self>) -> Box<dyn AbandonedWrite> {
        Box::new(Settled(Some(false)))
    }
}

impl AbandonedWrite for Settled<bool> {
    fn settled(&mut self) -> Option<bool> {
        self.0.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_file_is_unchanged_only_when_both_stamps_are_known_and_equal() {
        let stamp = FileStamp {
            modified_milliseconds: 1_000.0,
            size: 20,
        };
        let later = FileStamp {
            modified_milliseconds: 2_000.0,
            ..stamp
        };
        let longer = FileStamp { size: 21, ..stamp };
        assert!(unchanged_since_written(Some(stamp), Some(stamp)));
        assert!(!unchanged_since_written(Some(stamp), Some(later)));
        assert!(!unchanged_since_written(Some(stamp), Some(longer)));
        assert!(
            !unchanged_since_written(None, Some(stamp)),
            "never recorded"
        );
        assert!(!unchanged_since_written(Some(stamp), None), "not looked at");
    }
}
