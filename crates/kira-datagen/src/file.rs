// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

//! Files of records: 32 bytes that say what it is, then the records.

use std::error::Error;
use std::fmt;
use std::io::{self, Read, Write};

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
    let (chunks, rest) = body.as_chunks();
    if !rest.is_empty() {
        return Err(DataError::CutShort);
    }
    let records = chunks.iter().map(|&chunk| Record::from_bytes(chunk));
    records.collect::<Result<_, _>>().map_err(DataError::Record)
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
