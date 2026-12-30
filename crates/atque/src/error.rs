use thiserror::Error;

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
}

/// Result of the functions of this crate.
pub type Result<T> = std::result::Result<T, Error>;
