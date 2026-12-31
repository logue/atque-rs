//! MacBinary II: a data fork and a resource fork in one file.

use crate::bytes::{array, slice};
use crate::{Error, Result};

/// Size of the header, and the unit that each part is padded to.
const BLOCK: usize = 128;
/// Longest file name that fits in the header.
const MAX_NAME: usize = 63;
/// Version number of MacBinary II.
const VERSION: u8 = 129;

/// Contents of a MacBinary II file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MacBinary {
    /// File name in the encoding of the original system, up to 63 bytes.
    pub name: Vec<u8>,
    /// File type, such as `sceA`.
    pub file_type: [u8; 4],
    /// Creator, such as `26.A`.
    pub creator: [u8; 4],
    /// Finder flags.
    pub finder_flags: u16,
    /// Creation time, in seconds since 1904-01-01.
    pub created: u32,
    /// Modification time, in seconds since 1904-01-01.
    pub modified: u32,
    /// Data fork.
    pub data_fork: Vec<u8>,
    /// Resource fork.
    pub resource_fork: Vec<u8>,
}

impl MacBinary {
    /// Reads a MacBinary II file.
    ///
    /// # Returns
    ///
    /// `None` if `bytes` is not MacBinary. Treat it as a bare data fork then.
    ///
    /// # Errors
    ///
    /// [`Error::OutOfBounds`] if the header is valid, but the file is cut off.
    pub fn parse(bytes: &[u8]) -> Result<Option<Self>> {
        let Some(header) = bytes.first_chunk::<BLOCK>() else {
            return Ok(None);
        };
        let name_len = usize::from(header[1]);
        if header[0] != 0
            || header[74] != 0
            || name_len > MAX_NAME
            || header[123] > VERSION
            || u16::from_be_bytes([header[124], header[125]]) != crc16(&header[..124])
        {
            return Ok(None);
        }

        let u32_at = |offset| array(header, offset, "MacBinary header").map(u32::from_be_bytes);
        let data_len = to_usize(u32_at(83)?, "data fork")?;
        let resource_len = to_usize(u32_at(87)?, "resource fork")?;
        let secondary_len = usize::from(u16::from_be_bytes([header[120], header[121]]));

        let data_start = BLOCK + secondary_len.next_multiple_of(BLOCK);
        let data_fork = slice(bytes, data_start, data_len, "data fork")?;
        let resource_fork = if resource_len == 0 {
            &[]
        } else {
            let start = data_start + data_len.next_multiple_of(BLOCK);
            slice(bytes, start, resource_len, "resource fork")?
        };

        Ok(Some(Self {
            name: header[2..2 + name_len].to_vec(),
            file_type: array(header, 65, "MacBinary header")?,
            creator: array(header, 69, "MacBinary header")?,
            finder_flags: u16::from_be_bytes([header[73], header[101]]),
            created: u32_at(91)?,
            modified: u32_at(95)?,
            data_fork: data_fork.to_vec(),
            resource_fork: resource_fork.to_vec(),
        }))
    }

    /// Writes a MacBinary II file.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] if the name or a fork does not fit in the format.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        if self.name.len() > MAX_NAME {
            return Err(Error::TooLarge("file name"));
        }
        // Readers treat the sizes as signed numbers.
        let fork_len = |fork: &[u8], what| {
            i32::try_from(fork.len())
                .map(i32::to_be_bytes)
                .map_err(|_| Error::TooLarge(what))
        };
        let [flags_high, flags_low] = self.finder_flags.to_be_bytes();

        let mut header = [0; BLOCK];
        header[1] = self.name.len() as u8;
        header[2..2 + self.name.len()].copy_from_slice(&self.name);
        header[65..69].copy_from_slice(&self.file_type);
        header[69..73].copy_from_slice(&self.creator);
        header[73] = flags_high;
        header[83..87].copy_from_slice(&fork_len(&self.data_fork, "data fork")?);
        header[87..91].copy_from_slice(&fork_len(&self.resource_fork, "resource fork")?);
        header[91..95].copy_from_slice(&self.created.to_be_bytes());
        header[95..99].copy_from_slice(&self.modified.to_be_bytes());
        header[101] = flags_low;
        header[122] = VERSION;
        header[123] = VERSION;
        let crc = crc16(&header[..124]);
        header[124..126].copy_from_slice(&crc.to_be_bytes());

        let mut out = header.to_vec();
        for fork in [&self.data_fork, &self.resource_fork] {
            out.extend_from_slice(fork);
            out.resize(out.len().next_multiple_of(BLOCK), 0);
        }
        Ok(out)
    }
}

/// Replaces the forks of a MacBinary II file.
///
/// Unlike [`MacBinary::to_bytes`], this keeps every other byte, such as header
/// fields without a meaning here and the comment after the resource fork.
///
/// # Arguments
///
/// * `file` - A file that [`MacBinary::parse`] can read.
/// * `data` - The new data fork.
/// * `resources` - The new resource fork, which must be as long as the old one.
///
/// # Errors
///
/// [`Error::TooLarge`] if the fork does not fit in the format, and
/// [`Error::OutOfBounds`] if the file is cut off.
pub(crate) fn replace_forks(file: &[u8], data: &[u8], resources: &[u8]) -> Result<Vec<u8>> {
    let u16_at = |offset| array(file, offset, "MacBinary header").map(u16::from_be_bytes);
    let old_len = to_usize(
        u32::from_be_bytes(array(file, 83, "MacBinary header")?),
        "data fork",
    )?;
    let new_len = i32::try_from(data.len()).map_err(|_| Error::TooLarge("data fork"))?;
    let start = BLOCK + usize::from(u16_at(120)?).next_multiple_of(BLOCK);
    // The last fork of a file may lack its padding.
    let end = start + old_len.next_multiple_of(BLOCK);
    let after = file.get(end..).unwrap_or_default();
    let after_resources = after
        .get(resources.len()..)
        .ok_or(Error::OutOfBounds("resource fork"))?;

    let mut out = slice(file, 0, start, "MacBinary header")?.to_vec();
    out[83..87].copy_from_slice(&new_len.to_be_bytes());
    let crc = crc16(&out[..124]);
    out[124..126].copy_from_slice(&crc.to_be_bytes());
    out.extend_from_slice(data);
    out.resize(out.len().next_multiple_of(BLOCK), 0);
    out.extend_from_slice(resources);
    out.extend_from_slice(after_resources);
    Ok(out)
}

/// Converts a size from the header, which may exceed `usize` on small targets.
fn to_usize(value: u32, what: &'static str) -> Result<usize> {
    // Sizes are signed in practice; this also keeps the padding from overflowing.
    i32::try_from(value)
        .ok()
        .and_then(|value| usize::try_from(value).ok())
        .ok_or(Error::OutOfBounds(what))
}

/// CRC-16 with the polynomial 0x1021 and the initial value 0, high bit first.
fn crc16(data: &[u8]) -> u16 {
    data.iter().fold(0, |crc, &byte| {
        (0..8).fold(crc ^ (u16::from(byte) << 8), |crc, _| {
            if crc & 0x8000 == 0 {
                crc << 1
            } else {
                (crc << 1) ^ 0x1021
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> MacBinary {
        MacBinary {
            name: b"Map".to_vec(),
            file_type: *b"sceA",
            creator: *b"26.A",
            finder_flags: 0x0100,
            created: 1,
            modified: 2,
            data_fork: vec![1; 130],
            resource_fork: vec![2; 5],
        }
    }

    #[test]
    fn crc16_matches_the_published_check_value() {
        assert_eq!(crc16(b"123456789"), 0x31C3);
    }

    #[test]
    fn restores_what_it_wrote() {
        let bytes = sample().to_bytes().unwrap();
        assert_eq!(bytes.len(), 128 + 256 + 128);
        assert_eq!(MacBinary::parse(&bytes), Ok(Some(sample())));
    }

    #[test]
    fn skips_a_secondary_header() {
        let mut bytes = sample().to_bytes().unwrap();
        bytes[121] = 1;
        let crc = crc16(&bytes[..124]);
        bytes[124..126].copy_from_slice(&crc.to_be_bytes());
        bytes.splice(128..128, [9; 128]);
        assert_eq!(MacBinary::parse(&bytes), Ok(Some(sample())));
    }

    #[test]
    fn replacing_the_forks_keeps_everything_else() {
        let mut bytes = sample().to_bytes().unwrap();
        bytes[100] = 3; // length of the comment
        bytes[121] = 1;
        let crc = crc16(&bytes[..124]);
        bytes[124..126].copy_from_slice(&crc.to_be_bytes());
        bytes.splice(128..128, [9; 128]);
        bytes.extend(b"abc");

        let new = replace_forks(&bytes, &[7; 300], &[4; 5]).unwrap();
        let expected = MacBinary {
            data_fork: vec![7; 300],
            resource_fork: vec![4; 5],
            ..sample()
        };
        assert_eq!(MacBinary::parse(&new), Ok(Some(expected)));
        assert_eq!(new[128..256], [9; 128]);
        assert!(new.ends_with(b"abc"));
        assert_eq!(replace_forks(&new, &[1; 130], &[2; 5]), Ok(bytes));
    }

    #[test]
    fn does_not_recognize_other_files() {
        let mut bytes = sample().to_bytes().unwrap();
        bytes[65] ^= 1;
        assert_eq!(MacBinary::parse(&bytes), Ok(None));
        assert_eq!(MacBinary::parse(b"short"), Ok(None));
    }

    #[test]
    fn rejects_a_file_that_is_cut_off() {
        let bytes = sample().to_bytes().unwrap();
        assert_eq!(
            MacBinary::parse(&bytes[..200]),
            Err(Error::OutOfBounds("data fork"))
        );
        assert_eq!(
            MacBinary::parse(&bytes[..386]),
            Err(Error::OutOfBounds("resource fork"))
        );
    }

    #[test]
    fn rejects_a_long_name() {
        let file = MacBinary {
            name: vec![b'a'; 64],
            ..sample()
        };
        assert_eq!(file.to_bytes(), Err(Error::TooLarge("file name")));
    }
}
