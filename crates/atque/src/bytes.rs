//! Bounds-checked access to big-endian data.

use crate::{Error, Result};

/// Returns `len` bytes at `offset`.
///
/// # Errors
///
/// [`Error::OutOfBounds`] with `what` if the range is not inside `data`.
pub(crate) fn slice<'a>(
    data: &'a [u8],
    offset: usize,
    len: usize,
    what: &'static str,
) -> Result<&'a [u8]> {
    offset
        .checked_add(len)
        .and_then(|end| data.get(offset..end))
        .ok_or(Error::OutOfBounds(what))
}

/// Returns `N` bytes at `offset`, for use with `from_be_bytes`.
///
/// # Errors
///
/// [`Error::OutOfBounds`] with `what` if the range is not inside `data`.
pub(crate) fn array<const N: usize>(
    data: &[u8],
    offset: usize,
    what: &'static str,
) -> Result<[u8; N]> {
    let mut out = [0; N];
    out.copy_from_slice(slice(data, offset, N, what)?);
    Ok(out)
}

/// Reads an `i32` that must not be negative, such as an offset or a size.
///
/// # Errors
///
/// [`Error::OutOfBounds`] with `what` if it is negative or not inside `data`.
pub(crate) fn size(data: &[u8], offset: usize, what: &'static str) -> Result<usize> {
    usize::try_from(i32::from_be_bytes(array(data, offset, what)?))
        .map_err(|_| Error::OutOfBounds(what))
}
