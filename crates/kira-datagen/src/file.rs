// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Files of records: 32 bytes that say what it is, then the records.

use std::error::Error;
use std::fmt;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::Path;

use crate::record::{Record, RecordError};

/// The start of every file. The last byte before the zeros is the version.
const HEADER: [u8; 32] = *b"KIRADATA\x02\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";

/// Why a file of records could not be read.
#[derive(Debug)]
pub enum DataError {
    /// Reading failed.
    Io(io::Error),
    /// The file does not begin as a file of records does.
    Header,
    /// The file ends in the middle of a record.
    CutShort,
    /// A record makes no sense.
    Record(RecordError),
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => error.fmt(f),
            Self::Header => f.write_str("not a file of training data, or a different version"),
            Self::CutShort => f.write_str("the training data is cut short"),
            Self::Record(error) => error.fmt(f),
        }
    }
}

impl Error for DataError {}

impl From<io::Error> for DataError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Writes a file of records.
///
/// # Errors
///
/// Fails if writing does.
pub fn write_records(mut output: impl Write, records: &[Record]) -> io::Result<()> {
    output.write_all(&HEADER)?;
    for record in records {
        output.write_all(&record.to_bytes())?;
    }
    output.flush()
}

/// Reads a file of records.
///
/// # Errors
///
/// Fails if reading does, or if the file is not what [`write_records`] writes.
pub fn read_records(mut input: impl Read) -> Result<Vec<Record>, DataError> {
    let mut bytes = Vec::new();
    input.read_to_end(&mut bytes)?;
    let body = bytes.strip_prefix(&HEADER).ok_or(DataError::Header)?;
    parse(body)?.collect()
}

fn parse(body: &[u8]) -> Result<impl Iterator<Item = Result<Record, DataError>>, DataError> {
    let (chunks, rest) = body.as_chunks();
    if !rest.is_empty() {
        return Err(DataError::CutShort);
    }
    let records = chunks.iter().map(|&chunk| Record::from_bytes(chunk));
    Ok(records.map(|record| record.map_err(DataError::Record)))
}

/// Several files of records, one after the other, that stay on disk until
/// some of them are asked for.
#[derive(Debug, Default)]
pub struct RecordFiles {
    /// Each file, and which records of the whole are in it.
    files: Vec<(File, Range<u64>)>,
    count: u64,
}

/// How many bytes the header takes, and each record.
const SIZE: u64 = 32;

impl RecordFiles {
    /// Adds a file after the others.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read, or does not have the beginning and
    /// the length of a file of records.
    pub fn add(&mut self, path: &Path) -> Result<(), DataError> {
        let mut file = File::open(path)?;
        let mut header = Vec::new();
        Read::by_ref(&mut file)
            .take(SIZE)
            .read_to_end(&mut header)?;
        if header != HEADER {
            return Err(DataError::Header);
        }
        let length = file.metadata()?.len();
        if !length.is_multiple_of(SIZE) {
            return Err(DataError::CutShort);
        }
        let end = self.count + length / SIZE - 1;
        self.files.push((file, self.count..end));
        self.count = end;
        Ok(())
    }

    /// How many records there are.
    #[must_use]
    pub const fn count(&self) -> u64 {
        self.count
    }

    /// Reads some of the records and adds them to `into`.
    ///
    /// # Errors
    ///
    /// Fails if reading does, or if a record makes no sense.
    pub fn read(&mut self, range: Range<u64>, into: &mut Vec<Record>) -> Result<(), DataError> {
        let mut bytes = Vec::new();
        for (file, held) in &mut self.files {
            let (start, end) = (range.start.max(held.start), range.end.min(held.end));
            if start >= end {
                continue;
            }
            file.seek(SeekFrom::Start((start - held.start + 1) * SIZE))?;
            bytes.clear();
            let wanted = (end - start) * SIZE;
            Read::by_ref(file).take(wanted).read_to_end(&mut bytes)?;
            if u64::try_from(bytes.len()) != Ok(wanted) {
                return Err(DataError::CutShort);
            }
            for record in parse(&bytes)? {
                into.push(record?);
            }
        }
        Ok(())
    }

    /// Takes the last records away and returns them.
    ///
    /// # Errors
    ///
    /// Fails if they cannot be read.
    pub fn take_last(&mut self, count: u64) -> Result<Vec<Record>, DataError> {
        let start = self.count.saturating_sub(count);
        let mut last = Vec::new();
        self.read(start..self.count, &mut last)?;
        self.count = start;
        Ok(last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::GameResult;
    use calvin_core::Position;

    #[test]
    fn files_round_trip() {
        let record = Record::new(&Position::start(), 5, GameResult::Win, 9);
        let mut file = Vec::new();
        write_records(&mut file, &[record, record]).unwrap();
        assert_eq!(file.len(), 96);
        assert_eq!(read_records(&file[..]).unwrap(), [record, record]);
    }

    /// Records that can be told apart by their scores.
    fn numbered(scores: Range<i16>) -> Vec<Record> {
        let record = |score| Record::new(&Position::start(), score, GameResult::Win, 9);
        scores.map(record).collect()
    }

    #[test]
    fn files_are_read_in_pieces() {
        let folder = tempfile::tempdir().unwrap();
        let mut files = RecordFiles::default();
        for (name, scores) in [("a", 0..5), ("b", 5..5), ("c", 5..12)] {
            let path = folder.path().join(name);
            write_records(File::create(&path).unwrap(), &numbered(scores)).unwrap();
            files.add(&path).unwrap();
        }
        assert_eq!(files.count(), 12);
        let mut read = |range| {
            let mut records = Vec::new();
            files.read(range, &mut records).unwrap();
            records
        };
        assert_eq!(read(3..8), numbered(3..8));
        assert_eq!(read(0..2), numbered(0..2));
        assert_eq!(read(10..99), numbered(10..12));
        assert_eq!(files.take_last(8).unwrap(), numbered(4..12));
        assert_eq!(files.count(), 4);
        assert_eq!(files.take_last(8).unwrap(), numbered(0..4));
        assert_eq!(files.count(), 0);
    }

    #[test]
    fn bad_files_are_not_added() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("data");
        let mut files = RecordFiles::default();
        assert!(matches!(files.add(&path), Err(DataError::Io(_))));
        std::fs::write(&path, b"KIRADATA").unwrap();
        assert!(matches!(files.add(&path), Err(DataError::Header)));
        let mut bytes = HEADER.to_vec();
        bytes.extend([0xFF; 40]);
        std::fs::write(&path, &bytes).unwrap();
        assert!(matches!(files.add(&path), Err(DataError::CutShort)));
        // Whether the records make sense shows when they are read.
        std::fs::write(&path, &bytes[..64]).unwrap();
        files.add(&path).unwrap();
        assert!(matches!(files.take_last(1), Err(DataError::Record(_))));
        // A file that has shrunk since.
        std::fs::write(&path, HEADER).unwrap();
        assert!(matches!(files.take_last(1), Err(DataError::CutShort)));
    }

    #[test]
    fn bad_files_are_refused() {
        let mut file = Vec::new();
        let record = Record::new(&Position::start(), 5, GameResult::Win, 9);
        write_records(&mut file, &[record]).unwrap();
        let error = |bytes: &[u8]| read_records(bytes).unwrap_err().to_string();
        assert!(error(b"KIRADATA\x01").contains("version"));
        assert!(error(&file[..60]).contains("cut short"));
        file[58] = 3;
        assert!(error(&file).contains("record"));
        let lost = DataError::from(io::Error::other("lost"));
        assert_eq!(lost.to_string(), "lost");
    }
}
