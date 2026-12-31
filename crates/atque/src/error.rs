use thiserror::Error;

use crate::encoding::TextEncoding;

/// Reasons why a file cannot be read or written.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum Error {
    /// The file ends before the named part, or an offset points outside it.
    #[error("{0} is outside the file")]
    OutOfBounds(&'static str),

    /// The version in the WAD header is not one of 0, 1, 2 and 4.
    #[error("unsupported WAD version {0}")]
    UnsupportedVersion(i16),

    /// The file contradicts itself.
    #[error("invalid data: {0}")]
    Invalid(&'static str),

    /// The value does not fit in its field in the file.
    #[error("{0} is too large for the file format")]
    TooLarge(&'static str),

    /// Text of a scenario is not valid in the encoding.
    #[error("the byte at offset {offset} is not valid {encoding}")]
    Undecodable {
        /// Encoding that was used to read the text.
        encoding: TextEncoding,
        /// Position of the first invalid byte in the text.
        offset: usize,
    },

    /// The encoding of the scenario does not have a character of the text.
    #[error("{character:?} (line {line}, column {column}) does not exist in {encoding}")]
    Unencodable {
        /// Encoding of the scenario.
        encoding: TextEncoding,
        /// The character that cannot be stored.
        character: char,
        /// Line of the character, counted from 1.
        line: usize,
        /// Column of the character, counted in characters from 1.
        column: usize,
    },

    /// A string is longer than its length field allows.
    #[error("the string in line {line} has {length} bytes, but the limit is {limit}")]
    StringTooLong {
        /// Line of the string, counted from 1.
        line: usize,
        /// Length of the string in the encoding of the scenario, in bytes.
        length: usize,
        /// Longest length allowed, in bytes.
        limit: usize,
    },

    /// A backslash in a text file does not start a known escape.
    #[error("unknown escape in line {line}, column {column}; write a backslash as \\\\")]
    InvalidEscape {
        /// Line of the backslash, counted from 1.
        line: usize,
        /// Column of the backslash, counted in characters from 1.
        column: usize,
    },

    /// A terminal text file does not follow the format.
    #[error("line {line}: {reason}")]
    TerminalSyntax {
        /// Line of the mistake, counted from 1.
        line: usize,
        /// What is wrong.
        reason: &'static str,
    },

    /// The format is known, but Atque-rs cannot read it yet.
    #[error("{0} are not supported yet")]
    Unsupported(&'static str),

    /// A file of a scenario folder cannot be merged.
    #[error("{path}: {source}")]
    File {
        /// Path in the scenario folder.
        path: String,
        /// What is wrong with the file.
        source: Box<Error>,
    },
}

/// Result of the functions of this crate.
pub type Result<T> = std::result::Result<T, Error>;
