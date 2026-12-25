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
//! only when it means to use them. A file made elsewhere — a MIDI file or a WAV a render worker
//! made — is held the same way, and written or downloaded as the held file it is, so its bytes
//! never pass through the application.

use evil_render::SourceKind;

pub use crate::file_names::{PROJECT_KINDS, pad_file_name, project_file_name};
use crate::instruments::SoundKind;
use crate::render_elsewhere::LocalTime;

/// The most bytes of a project the browser opens: the largest measured size whose open, in the
/// slower of the two browsers, keeps its longest frame within half a second and its memory well
/// within the page's. A project is refused by its reported size before it is read, and a read
/// asks for one byte more, so a file that grew is refused too.
pub const OPEN_LIMIT_BYTES: u64 = 19 * 1_048_576;

/// The most bytes of a Standard MIDI File the browser imports, refused as a project too large to
/// open is. Measured in Firefox, the slower browser, over five imports and a Save of the fifth:
/// files of dense notes and of a tempo change at every tick import at 4 MiB with their longest
/// frame at 236 and 140 ms and the application's memory at 301 MiB, and fail the half-second bound
/// at 16 MiB. A file of many short tracks is bounded by its count, not its bytes: see
/// `IMPORT_TRACK_LIMIT`. The fifth file's Save, 639 ms at 4 MiB of dense notes, is reported and
/// not bounded.
pub const IMPORT_LIMIT_BYTES: u64 = 4 * 1_048_576;

/// The most tracks a Standard MIDI File the browser imports may hold. A song of thousands of
/// tracks takes seconds a frame however few bytes it is — 10,922 one-note tracks in 256 KiB took
/// over two — so the count is refused before the file is imported.
pub const IMPORT_TRACK_LIMIT: u16 = 512;

/// The most bytes of a recording the browser recovers a rhythm from, refused by its picked size
/// before anything is read or posted. Measured with `RECOVER_LIMIT_FRAMES` in both browsers over
/// noise as 8-bit mono, 16-bit stereo and 32-bit stereo: at 64 MiB the largest growth of the
/// browser's resident memory while a draft is made is 663 MiB, under the bound of 1024; at 128 MiB
/// 8-bit mono grows it by 1300.
pub const RECOVER_LIMIT_BYTES: u64 = 64 * 1_048_576;

/// The most frames of a recording the browser's worker decodes, read from its header before a
/// sample is: thirty minutes at 48 kHz. The decoding makes one `f32` a frame whatever the file's
/// width and channels, so bytes alone would not bound it were `RECOVER_LIMIT_BYTES` raised: thirty
/// minutes of 8-bit mono grew the browser's resident memory by 1026 MiB, and sixty ran the worker
/// out of memory. Under today's bytes no recording reaches it, since one byte a frame is the least
/// a WAV takes.
pub const RECOVER_LIMIT_FRAMES: u64 = 30 * 60 * 48_000;

/// The most bytes of a patch or a kit the browser loads, refused by its picked size before it is
/// read. Measured in both browsers with kits and sample-oscillator patches of 32, 64 and 128 MiB,
/// each inspected and then played in a song at the track-minutes' limit: at 64 MiB both kinds
/// play with the worker within its estimate, the browser's growth mostly the song's own; at
/// 128 MiB a patch's render is over its estimate.
pub const LOADED_LIMIT_BYTES: u64 = 64 * 1_048_576;

/// The most bytes of samples a sound may have to be played live in the browser, each distinct
/// sample counted once: twice that, one sound sounding and another being taken up beside it, fits
/// in what the worklet that plays it may take.
pub const LIVE_SAMPLE_LIMIT_BYTES: usize = 96 * 1_048_576;
/// The most bytes of samples a drum bank may have to be played from its pads in a browser: half a
/// minute of one stereo pad at 48,000, which a page still opens without standing still.
pub const LIVE_BANK_SAMPLE_LIMIT_BYTES: usize = BANK_SAMPLE_LIMIT * size_of::<f32>();

/// The most samples a drum bank opened in the browser may hold in all, both channels counted: one
/// stereo pad of thirty seconds at 48,000. They are counted as the bank's text is parsed, which
/// stops at the limit. Measured to the longest frame of the first open, from the file's bytes to a
/// bank drawn and sent to be played, of a bank at this limit and at `BANK_LIMIT_BYTES`: 223 ms in
/// Chromium and 164 in an installed Firefox at the median, and 388 and 436 at the worst, on the
/// slow cores of a busy machine. The bound of half a second was judged in those two, since the
/// tests' Firefox never optimizes, and took 687.
pub const BANK_SAMPLE_LIMIT: usize = 2_880_000;

/// The most bytes of a drum bank the browser opens to edit it, refused by its picked size before
/// it is read. A sample is written in 17 characters at the most, so a bank within
/// `BANK_SAMPLE_LIMIT` can be saved within this and opened again. It bounds as well what is read
/// for one pad, whose samples are counted from the sound file's header before one is decoded.
/// Measured in Chromium and an installed Firefox with that limit, over ten banks opened one after
/// another: the application's memory settled at 162 MiB with banks of 64 MiB, and is less at
/// this.
pub const BANK_LIMIT_BYTES: u64 = 48 * 1_048_576;

/// The most bytes of a patch the browser reads to play or edit it, refused by its picked size before
/// it is read, and the most it saves one with, so that it can open it again: its text is parsed, and
/// written, within one frame, which may take half a second. At this size, all of it samples, the
/// frame that takes the patch up to play takes 271 ms in Firefox, the slower browser, and 62 ms in
/// Chromium; at 29 MiB the frame that opens it as a draft takes 265 ms in Firefox, and the one that
/// writes it 182 ms.
pub const LIVE_PATCH_LIMIT_BYTES: u64 = 32 * 1_048_576;

/// The most bytes of that which may stand outside its strings: a patch written before its samples
/// were strings has them there as numbers, which take far longer to parse. What takes longest is a
/// stereo sample written with one digit a value, the most values a byte gives: at 8 MiB 417 ms in
/// Firefox, the slower browser, and 110 ms in Chromium, and at 16 MiB 828 and 211.
pub const LIVE_NUMBERS_LIMIT_BYTES: u64 = 8 * 1_048_576;

/// The most files one Load files… takes; a pick of more is refused whole.
pub const LOADED_PICK_LIMIT: usize = 64;

/// Whether a Standard MIDI File holds more than `limit` tracks, counted as the importer reads
/// them: inside a `RIFF` file's `RMID` form if it is one, past chunks it does not know, and every
/// `MTrk` after the header whatever count the header declares, the last one to the end of the
/// bytes if it claims more. Only chunk headers are read, eight bytes each, each chunk's body passed
/// over by its length, and the walk ends at the first track past the limit. Bytes that are not
/// such a file are not over it: the importer refuses them in its own words.
pub fn midi_has_more_tracks_than(bytes: &[u8], limit: usize) -> bool {
    let mut rest = if bytes.starts_with(b"RIFF") {
        match riff_midi_data(bytes) {
            Some(data) => data,
            None => return false,
        }
    } else {
        bytes
    };
    let mut header_read = false;
    let mut tracks = 0;
    while let [a, b, c, d, after_id @ ..] = rest
        && let Some((length, after)) = chunk_length(after_id, u32::from_be_bytes)
    {
        match &[*a, *b, *c, *d] {
            b"MThd" => header_read = true,
            b"MTrk" if header_read => {
                tracks += 1;
                if tracks > limit {
                    return true;
                }
            }
            _ => {}
        }
        rest = &after[length.min(after.len())..];
    }
    false
}

/// A chunk's four-byte length, read by `read`, and the bytes after it; none if they are cut short.
fn chunk_length(bytes: &[u8], read: fn([u8; 4]) -> u32) -> Option<(usize, &[u8])> {
    match bytes {
        [one, two, three, four, after @ ..] => {
            Some((read([*one, *two, *three, *four]) as usize, after))
        }
        _ => None,
    }
}

/// The MIDI file a `RIFF` file's `RMID` form carries as its `data` chunk, as the importer finds
/// it: RIFF's lengths are little-endian, and a chunk of odd length is followed by a pad byte.
fn riff_midi_data(bytes: &[u8]) -> Option<&[u8]> {
    let (length, after) = chunk_length(bytes.get(4..)?, u32::from_le_bytes)?;
    let mut chunks = after[..length.min(after.len())].strip_prefix(b"RMID")?;
    while let [a, b, c, d, after_id @ ..] = chunks
        && let Some((length, after)) = chunk_length(after_id, u32::from_le_bytes)
    {
        let body = &after[..length.min(after.len())];
        if &[*a, *b, *c, *d] == b"data" {
            return Some(body);
        }
        let padded = length.saturating_add(length % 2);
        chunks = &after[padded.min(after.len())..];
    }
    None
}

/// What kind of file is picked, or given a place: the extensions a pick filters by, and the type
/// and extension a picker offers for a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Project,
    Midi,
    Wav,
    Zip,
    /// A synth patch, loaded into the sound library, opened in the Synth view or saved.
    Patch,
    /// A drum kit, loaded into the sound library, or a bank opened in the Pads view or saved.
    Kit,
    /// A sound for one pad, or for an oscillator or a key zone of a patch.
    Audio,
}

/// The one extension each kind of sound is picked by, as the desktop's dialog filters it.
const PATCH_EXTENSIONS: [&str; 1] = [SoundKind::Synth.extension()];
const KIT_EXTENSIONS: [&str; 1] = [SoundKind::Kit.extension()];

impl FileKind {
    /// The extensions a file of this kind is picked by, the first the one a place is given.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Project => &PROJECT_KINDS,
            Self::Midi => &["mid", "midi"],
            Self::Wav => &["wav"],
            Self::Zip => &["zip"],
            Self::Patch => &PATCH_EXTENSIONS,
            Self::Kit => &KIT_EXTENSIONS,
            Self::Audio => &["wav", "aif", "aiff", "aifc"],
        }
    }

    /// What a picker calls a file of this kind.
    pub fn description(self) -> &'static str {
        match self {
            Self::Project => "MIDI Evil project",
            Self::Midi => "Standard MIDI File",
            Self::Wav => "WAV audio",
            Self::Zip => "Zip archive",
            Self::Patch => SoundKind::Synth.label(),
            Self::Kit => SoundKind::Kit.label(),
            Self::Audio => "WAV / AIFF audio",
        }
    }

    /// The media type a picker filters a place by.
    pub fn media_type(self) -> &'static str {
        match self {
            Self::Project | Self::Patch | Self::Kit => "application/json",
            Self::Midi => "audio/midi",
            Self::Wav | Self::Audio => "audio/wav",
            Self::Zip => "application/zip",
        }
    }

    /// The kind a sound of `kind` is picked as.
    pub fn of_sound(kind: SoundKind) -> Self {
        match kind {
            SoundKind::Synth => Self::Patch,
            SoundKind::Kit => Self::Kit,
        }
    }

    /// Whether `name` ends in one of this kind's extensions, in any case. A browser's filter is
    /// advice, so a picked file's name is asked again.
    pub fn names(self, name: &str) -> bool {
        self.extensions().iter().any(|extension| {
            name.len() > extension.len() + 1
                && name.is_char_boundary(name.len() - extension.len() - 1)
                && name[name.len() - extension.len() - 1..]
                    .strip_prefix('.')
                    .is_some_and(|ending| ending.eq_ignore_ascii_case(extension))
        })
    }
}

/// Chooses, reads and writes files elsewhere.
pub trait FilesElsewhere {
    /// Begins one pick of one file of `kind`. Dropping the handle ends the pick: a file chosen
    /// afterwards goes nowhere.
    fn pick(&mut self, kind: FileKind) -> Box<dyn PickHandle>;

    /// Begins one pick of any number of files of `kind`, answered with `Picked::Several`. Every
    /// file of it is let go by the front end when the handle is dropped before its answer is
    /// taken; once taken, each is the application's to let go.
    fn pick_several(&mut self, kind: FileKind) -> Box<dyn PickHandle>;

    /// Begins an inspection of `file` as a sound of `kind`: read where it is inspected, never in
    /// the application, and parsed as a render's loader parses it. Dropping the handle ends the
    /// inspection; the file stays held.
    fn inspect(&mut self, file: &HeldFile, kind: SourceKind) -> Box<dyn InspectHandle>;

    /// Begins reading at most `at_most` bytes of `file`, from its start.
    fn read(&mut self, file: &HeldFile, at_most: u64) -> Box<dyn ReadHandle>;

    /// Holds `bytes`, which the application made, as a pick holds the file it chose: to be written,
    /// inspected, read and let go as one. A front end that only downloads holds it all the same.
    fn hold(&mut self, name: &str, bytes: Vec<u8>) -> HeldFile;

    /// Lets go of a file the front end holds; asked of a file it no longer holds, does nothing.
    fn let_go(&mut self, file: HeldFile);

    /// Begins a save of a file of `kind` to `to`, offering `name` where a place is asked for or a
    /// download made.
    fn save(&mut self, to: SaveTo, name: &str, kind: FileKind) -> Box<dyn SaveHandle>;

    /// Drops the front end's entry for a place and nothing else: it never aborts or closes a write
    /// that is open on it. Asked twice, or of a place it never gave, it does nothing.
    fn forget(&mut self, place: SavePlace);

    /// How this front end saves, asked once, for the words of the help.
    fn saves_by(&self) -> SavesBy;

    /// The local time now, to the second, by the front end's clock: what a zip's entries are
    /// dated with.
    fn local_time(&self) -> LocalTime;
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
    /// What a pick of several files chose, in the order the browser lists them.
    Several(Vec<HeldFile>),
    Cancelled,
}

/// What an inspection learned of a picked patch or kit: the name inside it, what assigning a
/// patch copies to its instrument — nothing, for a kit — the CRC-32 of the bytes it read, which
/// every render it is given to checks its bytes against, and its sound's costs, which every
/// estimate of a render that plays it charges.
#[derive(Debug, Clone, PartialEq)]
pub struct Inspected {
    pub name: String,
    pub midi_program: Option<u8>,
    pub send_gains: [f32; evil_synth::SEND_COUNT],
    pub crc: u32,
    pub costs: evil_render::SoundCosts,
}

/// One inspection begun.
pub trait InspectHandle {
    /// Nothing yet, then once what was learned, or why the file is refused: the loader's words,
    /// or the reading's.
    fn answer(&mut self) -> Option<Result<Inspected, String>>;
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
    /// A place is asked for a made file, or it is downloaded; a place chosen that is the same file
    /// as this kept place, the open project's, is refused unwritten.
    AskApartFrom(SavePlace),
    /// The place an earlier write went to.
    Kept(SavePlace),
}

/// What a save handle asks of the application before it writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveWants {
    /// The place is known: the body, now. `name` is the file's as the browser reports it.
    Body { name: String },
    /// The kept place's file is not as the last write left it, or could not be looked at; or a
    /// chosen place's file is not as it was when it was chosen, asked once the body is given. The
    /// application answers with `replace`, or drops the handle.
    Changed { name: String },
    /// The chosen file is one an abandoned write is still writing.
    SameAsAbandoned { name: String },
}

/// What is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveBody {
    Bytes(Vec<u8>),
    /// A file the front end holds, written or downloaded as it is. The front end keeps its own
    /// reference for as long as the write or the download needs it; the application lets the
    /// held file go when its operation ends.
    Held(HeldFile),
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
    /// save whose picker refused to open on a framed page, which turned it and the rest of the
    /// visit to downloads.
    Downloaded {
        name: String,
        picker_refused: bool,
    },
    Cancelled,
    /// The picker refused to open on a page that is not framed, where a refusal says nothing of
    /// the visit: the save ends, and the next is asked for a place again.
    PickerRefused,
    /// A chosen place could not be looked at: the browser's own words, or none when it did not
    /// answer in time.
    LookFailed(Option<String>),
    /// The place chosen is the same file as the kept place it was asked apart from.
    OpenProjectsFile,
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

/// Whether a chosen place's file is as it was when it was chosen: absent then and now, or with
/// the same stamp. A file that could not be looked at when the body was given (`None`) is a
/// change, as anything not known is.
pub fn unchanged_since_chosen(
    at_choice: Option<FileStamp>,
    now: Option<Option<FileStamp>>,
) -> bool {
    match (at_choice, now) {
        (None, Some(None)) => true,
        (Some(chosen), Some(Some(seen))) => chosen == seen,
        _ => false,
    }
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
    fn pick(&mut self, _kind: FileKind) -> Box<dyn PickHandle> {
        Box::new(Settled(Some(Picked::Cancelled)))
    }

    fn pick_several(&mut self, _kind: FileKind) -> Box<dyn PickHandle> {
        Box::new(Settled(Some(Picked::Cancelled)))
    }

    fn inspect(&mut self, _file: &HeldFile, _kind: SourceKind) -> Box<dyn InspectHandle> {
        Box::new(Settled(Some(Err("there is no file to read".to_owned()))))
    }

    fn read(&mut self, _file: &HeldFile, _at_most: u64) -> Box<dyn ReadHandle> {
        Box::new(Settled(Some(ReadAnswer::Failed(
            "there is no file to read".to_owned(),
        ))))
    }

    fn hold(&mut self, name: &str, bytes: Vec<u8>) -> HeldFile {
        HeldFile {
            number: 0,
            name: name.to_owned(),
            size: bytes.len() as u64,
        }
    }

    fn let_go(&mut self, _file: HeldFile) {}

    fn save(&mut self, _to: SaveTo, _name: &str, _kind: FileKind) -> Box<dyn SaveHandle> {
        Box::new(NoSave)
    }

    fn forget(&mut self, _place: SavePlace) {}

    fn saves_by(&self) -> SavesBy {
        SavesBy::Downloading
    }

    fn local_time(&self) -> LocalTime {
        LocalTime::default()
    }
}

/// An answer had before it was asked for.
struct Settled<Answer>(Option<Answer>);

impl PickHandle for Settled<Picked> {
    fn answer(&mut self) -> Option<Picked> {
        self.0.take()
    }
}

impl InspectHandle for Settled<Result<Inspected, String>> {
    fn answer(&mut self) -> Option<Result<Inspected, String>> {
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

    #[test]
    fn a_chosen_file_is_unchanged_when_absent_both_times_or_stamped_alike() {
        let stamp = FileStamp {
            modified_milliseconds: 1_000.0,
            size: 0,
        };
        let written = FileStamp { size: 9, ..stamp };
        assert!(
            unchanged_since_chosen(None, Some(None)),
            "absent both times"
        );
        assert!(unchanged_since_chosen(Some(stamp), Some(Some(stamp))));
        assert!(
            !unchanged_since_chosen(None, Some(Some(stamp))),
            "made meanwhile"
        );
        assert!(
            !unchanged_since_chosen(Some(stamp), Some(None)),
            "removed meanwhile"
        );
        assert!(!unchanged_since_chosen(Some(stamp), Some(Some(written))));
        assert!(!unchanged_since_chosen(Some(stamp), None), "not looked at");
        assert!(!unchanged_since_chosen(None, None), "not looked at");
    }

    #[test]
    fn a_kind_names_a_file_by_its_extension_in_any_case() {
        assert!(FileKind::Midi.names("bach.mid"));
        assert!(FileKind::Midi.names("BACH.MIDI"));
        assert!(FileKind::Midi.names("a.b.Mid"));
        assert!(!FileKind::Midi.names("bach.mid.txt"));
        assert!(!FileKind::Midi.names(".mid"));
        assert!(!FileKind::Midi.names("mid"));
        assert!(!FileKind::Midi.names("bachmid"));
        assert!(!FileKind::Midi.names("é.mïd"));
        assert!(FileKind::Project.names("song.RMP"));
        assert_eq!(FileKind::Wav.extensions(), &["wav"]);
        assert!(FileKind::Patch.names("Lead.JSON"));
        assert!(!FileKind::Patch.names("lead.txt"));
        assert!(FileKind::Kit.names("drums.evilkit"));
        assert!(!FileKind::Kit.names("drums.json"));
        assert_eq!(FileKind::of_sound(SoundKind::Kit), FileKind::Kit);
        for name in ["hat.wav", "hat.AIF", "hat.aiff", "hat.aifc"] {
            assert!(FileKind::Audio.names(name), "{name}");
        }
        assert!(!FileKind::Audio.names("hat.mp3"));
    }
}
