//! The plainest zip: each entry stored, its CRC-32 and size known before its local header is
//! written, so no data descriptor; no zip64; names in ASCII, so no UTF-8 flag; version needed 1.0;
//! made by MS-DOS with no external attributes, so an extractor gives its own default permissions;
//! one DOS date and time for every entry. Given names, sizes, CRCs and a time, it returns each
//! entry's local header and then the central directory with its end record, as bytes. It knows
//! nothing of what the entries are or where the bytes go.
//!
//! Every count of bytes and every offset is a `u64`, added with a check: this runs where a
//! `usize` is 32 bits. The format's own fields are 32 and 16 bits, so a name of more than
//! 65,535 bytes, more than 65,535 entries, and an archive of more than 4 GiB less one byte are
//! refused whatever limits the caller holds it to.

/// What a stored zip spends on each entry beside its name and its bytes, and on its end. The
/// browser's estimate of an archive before its place counts the same, in `midi-evil`'s
/// `platform/zip.rs`, held to these by a test there.
pub const LOCAL_HEADER_BYTES: u64 = 30;
pub const DIRECTORY_RECORD_BYTES: u64 = 46;
pub const END_RECORD_BYTES: u64 = 22;

/// The format's own bounds, which no caller's limits move.
pub const MOST_BYTES: u64 = u32::MAX as u64;
pub const MOST_ENTRIES: u64 = u16::MAX as u64;
const MOST_NAME_BYTES: usize = u16::MAX as usize;

const LOCAL_HEADER_SIGNATURE: u32 = 0x0403_4B50;
const DIRECTORY_RECORD_SIGNATURE: u32 = 0x0201_4B50;
const END_RECORD_SIGNATURE: u32 = 0x0605_4B50;
/// Version 1.0, which stored entries need; made by MS-DOS, the high byte zero.
const VERSION: u16 = 10;

/// A DOS date and time, as a zip carries them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DosTime {
    pub date: u16,
    pub time: u16,
}

impl DosTime {
    /// A local time in the DOS form: the year held within 1980 to 2107, the month and the day
    /// never zero, and the seconds in twos, as the form keeps them.
    pub fn of(year: u16, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> Self {
        let year = year.clamp(1980, 2107) - 1980;
        let month = u16::from(month.clamp(1, 12));
        let day = u16::from(day.clamp(1, 31));
        let hour = u16::from(hour.min(23));
        let minute = u16::from(minute.min(59));
        let second = u16::from(second.min(59));
        Self {
            date: (year << 9) | (month << 5) | day,
            time: (hour << 11) | (minute << 5) | (second / 2),
        }
    }
}

/// Why `zip.rs` refuses what it is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZipError {
    NameNotAscii,
    NameTooLong,
    TooManyEntries,
    /// The archive would be more than 4 GiB less one byte.
    TooLarge,
}

impl std::fmt::Display for ZipError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::NameNotAscii => "an entry's name is not ASCII",
            Self::NameTooLong => "an entry's name is longer than a zip holds",
            Self::TooManyEntries => "more entries than a zip holds",
            Self::TooLarge => "larger than a zip holds",
        })
    }
}

/// An entry already written, as the directory names it.
struct Written {
    name: String,
    size: u64,
    crc: u32,
    offset: u64,
}

/// An archive being written in order: entries' headers handed out one by one, then the
/// directory.
pub struct ZipWriter {
    modified: DosTime,
    entries: Vec<Written>,
    /// The bytes of every header and entry handed out so far.
    written: u64,
    /// What the directory and the end record will take, for the entries so far.
    directory: u64,
}

impl ZipWriter {
    pub fn new(modified: DosTime) -> Self {
        Self {
            modified,
            entries: Vec::new(),
            written: 0,
            directory: END_RECORD_BYTES,
        }
    }

    /// The archive's bytes so far, and the directory and end record of the entries so far.
    pub fn bytes_with_the_directory(&self) -> u64 {
        self.written.saturating_add(self.directory)
    }

    /// The archive's bytes once an entry named `name` of `size` bytes is added, with the
    /// directory to come; refused if it is more than the format holds.
    pub fn bytes_with(&self, name: &str, size: u64) -> Result<u64, ZipError> {
        let name_bytes = name_bytes(name)?;
        LOCAL_HEADER_BYTES
            .checked_add(name_bytes)
            .and_then(|header| header.checked_add(size))
            .and_then(|entry| entry.checked_add(DIRECTORY_RECORD_BYTES))
            .and_then(|entry| entry.checked_add(name_bytes))
            .and_then(|entry| entry.checked_add(self.bytes_with_the_directory()))
            .filter(|bytes| *bytes <= MOST_BYTES)
            .ok_or(ZipError::TooLarge)
    }

    /// The local header of the next entry, named `name`, of `size` stored bytes whose CRC-32 is
    /// `crc`: its bytes follow it.
    pub fn local_header(&mut self, name: &str, size: u64, crc: u32) -> Result<Vec<u8>, ZipError> {
        if self.entries.len() as u64 >= MOST_ENTRIES {
            return Err(ZipError::TooManyEntries);
        }
        let total = self.bytes_with(name, size)?;
        let offset = self.written;
        let mut header = Vec::with_capacity(LOCAL_HEADER_BYTES as usize + name.len());
        put_u32(&mut header, LOCAL_HEADER_SIGNATURE);
        put_u16(&mut header, VERSION);
        // No flags: no data descriptor, no UTF-8 names.
        put_u16(&mut header, 0);
        // Stored.
        put_u16(&mut header, 0);
        put_u16(&mut header, self.modified.time);
        put_u16(&mut header, self.modified.date);
        put_u32(&mut header, crc);
        put_u32(&mut header, size as u32);
        put_u32(&mut header, size as u32);
        put_u16(&mut header, name.len() as u16);
        // No extra field.
        put_u16(&mut header, 0);
        header.extend_from_slice(name.as_bytes());
        let name_bytes = name.len() as u64;
        self.written = self.written + LOCAL_HEADER_BYTES + name_bytes + size;
        self.directory = self.directory + DIRECTORY_RECORD_BYTES + name_bytes;
        debug_assert_eq!(self.bytes_with_the_directory(), total);
        self.entries.push(Written {
            name: name.to_owned(),
            size,
            crc,
            offset,
        });
        Ok(header)
    }

    /// Makes the last entry's size in the directory a byte more than its header says: a negative
    /// control of the gate's, so an extractor's check of the two is seen to fail.
    #[cfg(feature = "gate")]
    pub fn misstate_the_last_size(&mut self) {
        if let Some(last) = self.entries.last_mut() {
            last.size += 1;
        }
    }

    /// The central directory of every entry handed out, and the end record.
    pub fn directory(&self) -> Vec<u8> {
        let mut directory = Vec::with_capacity(self.directory as usize);
        for entry in &self.entries {
            put_u32(&mut directory, DIRECTORY_RECORD_SIGNATURE);
            put_u16(&mut directory, VERSION);
            put_u16(&mut directory, VERSION);
            put_u16(&mut directory, 0);
            put_u16(&mut directory, 0);
            put_u16(&mut directory, self.modified.time);
            put_u16(&mut directory, self.modified.date);
            put_u32(&mut directory, entry.crc);
            put_u32(&mut directory, entry.size as u32);
            put_u32(&mut directory, entry.size as u32);
            put_u16(&mut directory, entry.name.len() as u16);
            // No extra field, no comment, disk zero, no internal or external attributes.
            put_u16(&mut directory, 0);
            put_u16(&mut directory, 0);
            put_u16(&mut directory, 0);
            put_u16(&mut directory, 0);
            put_u32(&mut directory, 0);
            put_u32(&mut directory, entry.offset as u32);
            directory.extend_from_slice(entry.name.as_bytes());
        }
        let directory_size = self.directory - END_RECORD_BYTES;
        put_u32(&mut directory, END_RECORD_SIGNATURE);
        put_u16(&mut directory, 0);
        put_u16(&mut directory, 0);
        put_u16(&mut directory, self.entries.len() as u16);
        put_u16(&mut directory, self.entries.len() as u16);
        put_u32(&mut directory, directory_size as u32);
        put_u32(&mut directory, self.written as u32);
        // No comment.
        put_u16(&mut directory, 0);
        directory
    }
}

/// A name's bytes, refused when it is not ASCII or longer than the format holds.
fn name_bytes(name: &str) -> Result<u64, ZipError> {
    if !name.is_ascii() {
        Err(ZipError::NameNotAscii)
    } else if name.len() > MOST_NAME_BYTES {
        Err(ZipError::NameTooLong)
    } else {
        Ok(name.len() as u64)
    }
}

fn put_u16(bytes: &mut Vec<u8>, value: u16) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn put_u32(bytes: &mut Vec<u8>, value: u32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crc::crc32;

    /// An entry as a reader written here finds it, from the directory and the local header both.
    #[derive(Debug, PartialEq)]
    struct ReadEntry {
        name: String,
        bytes: Vec<u8>,
        crc: u32,
        time: DosTime,
    }

    fn u16_at(bytes: &[u8], at: usize) -> u16 {
        u16::from_le_bytes([bytes[at], bytes[at + 1]])
    }

    fn u32_at(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    /// Reads a stored zip from its end record, checking every field this module writes.
    fn read(archive: &[u8]) -> Vec<ReadEntry> {
        let end = archive.len() - END_RECORD_BYTES as usize;
        assert_eq!(u32_at(archive, end), END_RECORD_SIGNATURE);
        let count = u16_at(archive, end + 10) as usize;
        assert_eq!(u16_at(archive, end + 8) as usize, count);
        let directory_size = u32_at(archive, end + 12) as usize;
        let directory_offset = u32_at(archive, end + 16) as usize;
        assert_eq!(directory_offset + directory_size, end);
        let mut at = directory_offset;
        let mut entries = Vec::new();
        for _ in 0..count {
            assert_eq!(u32_at(archive, at), DIRECTORY_RECORD_SIGNATURE);
            assert_eq!(u16_at(archive, at + 4), 10, "made by MS-DOS, 1.0");
            assert_eq!(u16_at(archive, at + 6), 10, "version needed 1.0");
            assert_eq!(u16_at(archive, at + 8), 0, "no flags");
            assert_eq!(u16_at(archive, at + 10), 0, "stored");
            let time = DosTime {
                time: u16_at(archive, at + 12),
                date: u16_at(archive, at + 14),
            };
            let crc = u32_at(archive, at + 16);
            let size = u32_at(archive, at + 20) as usize;
            assert_eq!(u32_at(archive, at + 24) as usize, size);
            let name_length = u16_at(archive, at + 28) as usize;
            assert_eq!(u32_at(archive, at + 38), 0, "no external attributes");
            let offset = u32_at(archive, at + 42) as usize;
            let name = String::from_utf8(archive[at + 46..at + 46 + name_length].to_vec()).unwrap();
            at += 46 + name_length;
            // The local header says the same.
            assert_eq!(u32_at(archive, offset), LOCAL_HEADER_SIGNATURE);
            assert_eq!(u16_at(archive, offset + 10), time.time);
            assert_eq!(u16_at(archive, offset + 12), time.date);
            assert_eq!(u32_at(archive, offset + 14), crc);
            assert_eq!(u32_at(archive, offset + 18) as usize, size);
            assert_eq!(u16_at(archive, offset + 26) as usize, name_length);
            let data = offset + 30 + name_length;
            let bytes = archive[data..data + size].to_vec();
            assert_eq!(crc32(&bytes), crc, "{name}");
            entries.push(ReadEntry {
                name,
                bytes,
                crc,
                time,
            });
        }
        assert_eq!(at, end);
        entries
    }

    fn archive_of(entries: &[(&str, &[u8])], modified: DosTime) -> Vec<u8> {
        let mut writer = ZipWriter::new(modified);
        let mut archive = Vec::new();
        for (name, bytes) in entries {
            archive.extend(
                writer
                    .local_header(name, bytes.len() as u64, crc32(bytes))
                    .unwrap(),
            );
            archive.extend_from_slice(bytes);
        }
        archive.extend(writer.directory());
        assert_eq!(archive.len() as u64, writer.bytes_with_the_directory());
        archive
    }

    #[test]
    fn a_reader_finds_every_entry_its_bytes_its_crc_and_its_time() {
        let modified = DosTime::of(2026, 12, 5, 13, 45, 31);
        let archive = archive_of(
            &[
                ("01-lead.wav", b"RIFF lead"),
                ("02-bass.wav", b""),
                ("03-pad.wav", &[7; 1_000]),
            ],
            modified,
        );
        let entries = read(&archive);
        let names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["01-lead.wav", "02-bass.wav", "03-pad.wav"]);
        assert_eq!(entries[0].bytes, b"RIFF lead");
        assert_eq!(entries[2].bytes, vec![7; 1_000]);
        assert!(entries.iter().all(|entry| entry.time == modified));
        assert_eq!(entries[0].crc, crc32(b"RIFF lead"));
    }

    #[test]
    fn an_empty_archive_is_its_end_record() {
        let archive = archive_of(&[], DosTime::of(2000, 1, 1, 0, 0, 0));
        assert_eq!(archive.len(), 22);
        assert!(read(&archive).is_empty());
    }

    #[test]
    fn the_dos_time_holds_its_year_month_and_day_within_the_form() {
        let time = DosTime::of(2026, 12, 5, 13, 45, 31);
        assert_eq!(time.date, ((2026 - 1980) << 9) | (12 << 5) | 5);
        assert_eq!(time.time, (13 << 11) | (45 << 5) | 15);
        assert_eq!(DosTime::of(1970, 0, 0, 0, 0, 0).date, (1 << 5) | 1);
        assert_eq!(
            DosTime::of(2200, 13, 40, 25, 61, 61),
            DosTime::of(2107, 12, 31, 23, 59, 59)
        );
    }

    #[test]
    fn a_name_not_ascii_or_too_long_is_refused() {
        let mut writer = ZipWriter::new(DosTime::of(2026, 1, 1, 0, 0, 0));
        assert_eq!(
            writer.local_header("é.wav", 0, 0),
            Err(ZipError::NameNotAscii)
        );
        let long = "a".repeat(65_536);
        assert_eq!(writer.local_header(&long, 0, 0), Err(ZipError::NameTooLong));
        assert!(writer.local_header(&long[1..], 0, 0).is_ok());
    }

    #[test]
    fn more_than_sixty_five_thousand_five_hundred_and_thirty_five_entries_are_refused() {
        let mut writer = ZipWriter::new(DosTime::of(2026, 1, 1, 0, 0, 0));
        for _ in 0..MOST_ENTRIES {
            writer.local_header("a", 0, 0).unwrap();
        }
        assert_eq!(
            writer.local_header("a", 0, 0),
            Err(ZipError::TooManyEntries)
        );
        let directory = writer.directory();
        assert_eq!(u16_at(&directory, directory.len() - 12), u16::MAX);
    }

    #[test]
    fn sizes_past_four_gibibytes_are_counted_in_sixty_four_bits_and_refused() {
        let mut writer = ZipWriter::new(DosTime::of(2026, 1, 1, 0, 0, 0));
        let name = "01-a.wav";
        let overhead = LOCAL_HEADER_BYTES + DIRECTORY_RECORD_BYTES + 2 * name.len() as u64;
        // The largest entry the format holds alone, to the byte.
        let largest = MOST_BYTES - END_RECORD_BYTES - overhead;
        assert_eq!(writer.bytes_with(name, largest), Ok(MOST_BYTES));
        assert_eq!(
            writer.bytes_with(name, largest + 1),
            Err(ZipError::TooLarge)
        );
        assert_eq!(
            writer.bytes_with(name, u64::from(u32::MAX) * 3),
            Err(ZipError::TooLarge)
        );
        assert_eq!(writer.bytes_with(name, u64::MAX), Err(ZipError::TooLarge));
        // Two entries of two gibibytes: each alone is held, together they are not.
        let two_gibibytes = 2 * 1_024 * 1_024 * 1_024;
        writer.local_header(name, two_gibibytes, 0).unwrap();
        assert_eq!(
            writer.bytes_with_the_directory(),
            two_gibibytes + overhead + END_RECORD_BYTES
        );
        assert_eq!(
            writer.local_header(name, two_gibibytes, 0),
            Err(ZipError::TooLarge)
        );
        // Refused, the writer is as it was.
        assert_eq!(
            writer.bytes_with_the_directory(),
            two_gibibytes + overhead + END_RECORD_BYTES
        );
        let small = writer.local_header("02-b.wav", 10, 0).unwrap();
        assert_eq!(u32_at(&small, 0), LOCAL_HEADER_SIGNATURE);
        // The second entry's offset, past the first entry's two gibibytes, is in the directory.
        let directory = writer.directory();
        let second = DIRECTORY_RECORD_BYTES as usize + name.len();
        assert_eq!(
            u64::from(u32_at(&directory, second + 42)),
            LOCAL_HEADER_BYTES + name.len() as u64 + two_gibibytes
        );
    }
}
