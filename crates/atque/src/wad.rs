//! WAD files: numbered levels that hold tagged chunks.
//!
//! Chunks are kept as they are, in their order, whether Atque-rs knows them or
//! not. See `app/docs/content/en/design/wad.md` for the format.

use std::fmt;

use crate::bytes::{array, size, slice};
use crate::{Error, Result};

const HEADER_SIZE: usize = 128;
const FILE_NAME_SIZE: usize = 64;
const CHECKSUM_OFFSET: usize = 68;
/// Offset of the level name in the level data of a directory entry.
const LEVEL_NAME_OFFSET: usize = 8;

/// Four-character tag of a chunk.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Tag(pub [u8; 4]);

impl Tag {
    /// Map info. A directory entry without it is not a level.
    pub const MAP_INFO: Self = Self(*b"Minf");
    /// Liquids.
    pub const MEDIA: Self = Self(*b"medi");
    /// Terminals.
    pub const TERMINAL: Self = Self(*b"term");
}

impl fmt::Debug for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "'{}'", self.0.escape_ascii())
    }
}

/// Tagged data of a level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// Type of the data.
    pub tag: Tag,
    /// Patch offset, 0 except in patch files. Versions 0 and 1 cannot store it.
    pub patch_offset: i32,
    /// Unchanged contents.
    pub data: Vec<u8>,
}

impl Chunk {
    /// Creates a chunk without a patch offset.
    pub fn new(tag: Tag, data: Vec<u8>) -> Self {
        Self {
            tag,
            patch_offset: 0,
            data,
        }
    }
}

/// Entry of the directory with its chunks: a level, or resources in files made
/// for Windows 95.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Level {
    /// Number of the level, or ID of the resources.
    pub index: i16,
    /// Level data from the directory: 74 bytes, or empty if the file has none.
    pub directory_data: Vec<u8>,
    /// Chunks in the order of the file. Tags may occur more than once.
    pub chunks: Vec<Chunk>,
}

impl Level {
    /// Returns the data of the first chunk with the tag.
    pub fn chunk(&self, tag: Tag) -> Option<&[u8]> {
        self.chunks
            .iter()
            .find(|chunk| chunk.tag == tag)
            .map(|chunk| chunk.data.as_slice())
    }

    /// Returns the name shown in the level selection, in the encoding of the game.
    pub fn name(&self) -> Option<&[u8]> {
        let name = self.directory_data.get(LEVEL_NAME_OFFSET..)?;
        name.split(|&byte| byte == 0).next()
    }
}

/// Contents of a WAD file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WadFile {
    /// Version of the container: 0, 1, 2 or 4.
    pub version: i16,
    /// Version of the data: 0 for Marathon and physics, 1 for Marathon 2.
    pub data_version: i16,
    /// NUL-terminated name in the encoding of the game.
    pub file_name: [u8; FILE_NAME_SIZE],
    /// Checksum of the file that this one modifies, or 0.
    pub parent_checksum: u32,
    /// Levels in the order of the directory.
    pub levels: Vec<Level>,
}

impl Default for WadFile {
    fn default() -> Self {
        Self {
            version: 4,
            data_version: 1,
            file_name: [0; FILE_NAME_SIZE],
            parent_checksum: 0,
            levels: Vec::new(),
        }
    }
}

impl WadFile {
    /// Reads a WAD file from a data fork.
    ///
    /// The checksum is not checked, because the game does not need it either.
    /// Use [`has_valid_checksum`] for that.
    ///
    /// # Errors
    ///
    /// [`Error::UnsupportedVersion`] if this is not a WAD file, and
    /// [`Error::OutOfBounds`] or [`Error::Invalid`] if it is damaged.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let header = slice(bytes, 0, HEADER_SIZE, "WAD header")?;
        let i16_at = |offset| array(header, offset, "WAD header").map(i16::from_be_bytes);
        let count_at = |offset| {
            usize::try_from(i16_at(offset)?).map_err(|_| Error::Invalid("negative size in header"))
        };

        let version = i16_at(0)?;
        let minimum = EntrySizes::of(version)?;
        let sizes = if is_old(version) {
            minimum
        } else {
            EntrySizes {
                chunk: count_at(80)?,
                directory: count_at(82)?,
            }
        };
        if sizes.chunk < minimum.chunk || sizes.directory < minimum.directory {
            return Err(Error::Invalid("entry size in header"));
        }

        let directory = size(header, 72, "directory")?;
        let data_size = count_at(78)?;
        let count = count_at(76)?;
        let mut remaining = bytes.len();
        let mut levels = Vec::new();
        for position in 0..count {
            let offset = position
                .checked_mul(sizes.directory + data_size)
                .and_then(|offset| offset.checked_add(directory))
                .ok_or(Error::OutOfBounds("directory"))?;
            let entry = slice(bytes, offset, sizes.directory, "directory")?;
            let index = if is_old(version) {
                position as i16 // `count` comes from an i16
            } else {
                i16::from_be_bytes(array(entry, 8, "directory")?)
            };
            let start = size(entry, 0, "level")?;
            let len = size(entry, 4, "level")?;

            levels.push(Level {
                index,
                directory_data: read_directory_data(
                    bytes,
                    offset + sizes.directory,
                    data_size,
                    position + 1 == count,
                )?,
                chunks: read_chunks(slice(bytes, start, len, "level")?, sizes.chunk)?,
            });

            // Overlapping levels could make a small file fill the memory.
            remaining = remaining
                .checked_sub(len)
                .ok_or(Error::Invalid("levels overlap"))?;
        }

        Ok(Self {
            version,
            data_version: i16_at(2)?,
            file_name: array(header, 4, "WAD header")?,
            parent_checksum: u32::from_be_bytes(array(header, 84, "WAD header")?),
            levels,
        })
    }

    /// Writes the WAD file with a new checksum.
    ///
    /// # Errors
    ///
    /// [`Error::UnsupportedVersion`] if the version is unknown,
    /// [`Error::Invalid`] if the version cannot store the levels, and
    /// [`Error::TooLarge`] if a value does not fit in the format.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let sizes = EntrySizes::of(self.version)?;
        let old = is_old(self.version);
        let data_size = self
            .levels
            .first()
            .map_or(0, |level| level.directory_data.len());

        let mut out = vec![0; HEADER_SIZE];
        let mut directory = Vec::new();
        for (position, level) in self.levels.iter().enumerate() {
            if level.directory_data.len() != data_size {
                return Err(Error::Invalid("level data differs in size"));
            }
            if old && usize::try_from(level.index) != Ok(position) {
                return Err(Error::Invalid("this version needs consecutive levels"));
            }
            let start = out.len();
            write_chunks(&mut out, &level.chunks, old)?;
            directory.extend(to_i32(start, "file")?);
            directory.extend(to_i32(out.len() - start, "level")?);
            if !old {
                directory.extend(level.index.to_be_bytes());
            }
            directory.extend(&level.directory_data);
        }

        let mut header = Vec::with_capacity(HEADER_SIZE);
        header.extend(self.version.to_be_bytes());
        header.extend(self.data_version.to_be_bytes());
        header.extend(self.file_name);
        header.extend([0; 4]); // checksum
        header.extend(to_i32(out.len(), "file")?);
        header.extend(to_i16(self.levels.len(), "number of levels")?);
        header.extend(to_i16(data_size, "level data")?);
        header.extend(to_i16(sizes.chunk, "chunk header")?);
        header.extend(to_i16(sizes.directory, "directory entry")?);
        header.extend(self.parent_checksum.to_be_bytes());
        out[..header.len()].copy_from_slice(&header);
        out.extend(directory);

        let checksum = crc32fast::hash(&out);
        out[CHECKSUM_OFFSET..CHECKSUM_OFFSET + 4].copy_from_slice(&checksum.to_be_bytes());
        Ok(out)
    }
}

/// Tells whether the checksum in the header of a WAD file is right.
///
/// # Returns
///
/// `false` also if the file is shorter than a header.
pub fn has_valid_checksum(bytes: &[u8]) -> bool {
    let Ok(stored) = array(bytes, CHECKSUM_OFFSET, "WAD header") else {
        return false;
    };
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(&bytes[..CHECKSUM_OFFSET]);
    hasher.update(&[0; 4]);
    hasher.update(&bytes[CHECKSUM_OFFSET + 4..]);
    hasher.finalize() == u32::from_be_bytes(stored)
}

/// Sizes that depend on the version of the file.
#[derive(Clone, Copy)]
struct EntrySizes {
    /// Header of a chunk.
    chunk: usize,
    /// Directory entry without the level data.
    directory: usize,
}

impl EntrySizes {
    fn of(version: i16) -> Result<Self> {
        match version {
            0 | 1 => Ok(Self {
                chunk: 12,
                directory: 8,
            }),
            2 | 4 => Ok(Self {
                chunk: 16,
                directory: 10,
            }),
            _ => Err(Error::UnsupportedVersion(version)),
        }
    }
}

/// Tells whether the version has short headers and no level index.
fn is_old(version: i16) -> bool {
    version < 2
}

fn read_directory_data(bytes: &[u8], offset: usize, len: usize, last: bool) -> Result<Vec<u8>> {
    // Some old merge tools wrote the last entry 2 bytes short.
    if last && len >= 2 && bytes.len().checked_sub(offset) == Some(len - 2) {
        let mut data = bytes[offset..].to_vec();
        data.resize(len, 0);
        return Ok(data);
    }
    slice(bytes, offset, len, "directory").map(<[u8]>::to_vec)
}

fn read_chunks(level: &[u8], header_size: usize) -> Result<Vec<Chunk>> {
    let mut chunks = Vec::new();
    let mut offset = 0;
    if level.is_empty() {
        return Ok(chunks);
    }
    loop {
        let header = slice(level, offset, header_size, "chunk header")?;
        let start = offset + header_size;
        let len = size(header, 8, "chunk")?;
        chunks.push(Chunk {
            tag: Tag(array(header, 0, "chunk header")?),
            patch_offset: if header_size >= 16 {
                i32::from_be_bytes(array(header, 12, "chunk header")?)
            } else {
                0
            },
            data: slice(level, start, len, "chunk")?.to_vec(),
        });

        let next = size(header, 4, "next chunk")?;
        if next == 0 {
            return Ok(chunks);
        }
        // Going back would loop forever.
        if next < start + len {
            return Err(Error::Invalid("chunks overlap"));
        }
        offset = next;
    }
}

fn write_chunks(out: &mut Vec<u8>, chunks: &[Chunk], old: bool) -> Result<()> {
    let level_start = out.len();
    let header_size = if old { 12 } else { 16 };
    for (position, chunk) in chunks.iter().enumerate() {
        let next = if position + 1 == chunks.len() {
            0
        } else {
            out.len() - level_start + header_size + chunk.data.len()
        };
        out.extend(chunk.tag.0);
        out.extend(to_i32(next, "level")?);
        out.extend(to_i32(chunk.data.len(), "chunk")?);
        if !old {
            out.extend(chunk.patch_offset.to_be_bytes());
        } else if chunk.patch_offset != 0 {
            return Err(Error::Invalid("this version has no patch offsets"));
        }
        out.extend(&chunk.data);
    }
    Ok(())
}

fn to_i16(value: usize, what: &'static str) -> Result<[u8; 2]> {
    i16::try_from(value)
        .map(i16::to_be_bytes)
        .map_err(|_| Error::TooLarge(what))
}

fn to_i32(value: usize, what: &'static str) -> Result<[u8; 4]> {
    i32::try_from(value)
        .map(i32::to_be_bytes)
        .map_err(|_| Error::TooLarge(what))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(index: i16, name: &[u8]) -> Level {
        let mut directory_data = vec![0; 74];
        directory_data[8..8 + name.len()].copy_from_slice(name);
        Level {
            index,
            directory_data,
            chunks: vec![
                Chunk::new(Tag::MAP_INFO, vec![1; 88]),
                Chunk::new(Tag(*b"????"), vec![2, 3, 4]),
                Chunk::new(Tag::MEDIA, Vec::new()),
                Chunk::new(Tag(*b"????"), vec![5]),
            ],
        }
    }

    fn sample() -> WadFile {
        WadFile {
            parent_checksum: 7,
            levels: vec![level(3, b"Arrival"), level(-1, b"")],
            ..WadFile::default()
        }
    }

    #[test]
    fn keeps_order_duplicates_and_empty_chunks() {
        let bytes = sample().to_bytes().unwrap();
        assert!(has_valid_checksum(&bytes));
        assert_eq!(WadFile::parse(&bytes), Ok(sample()));
    }

    #[test]
    fn finds_names_and_chunks() {
        let level = level(3, b"Arrival");
        assert_eq!(level.name(), Some(&b"Arrival"[..]));
        assert_eq!(level.chunk(Tag(*b"????")), Some(&[2, 3, 4][..]));
        assert_eq!(level.chunk(Tag::TERMINAL), None);
        assert_eq!(Level::default().name(), None);
    }

    #[test]
    fn supports_every_version() {
        for version in [0, 1, 2, 4] {
            let mut wad = sample();
            wad.version = version;
            wad.levels[0].index = 0;
            wad.levels[1].index = 1;
            assert_eq!(WadFile::parse(&wad.to_bytes().unwrap()), Ok(wad));
        }
    }

    #[test]
    fn rejects_unknown_versions() {
        let mut bytes = sample().to_bytes().unwrap();
        bytes[1] = 3;
        assert_eq!(WadFile::parse(&bytes), Err(Error::UnsupportedVersion(3)));
    }

    #[test]
    fn old_versions_refuse_what_they_cannot_store() {
        let mut wad = sample();
        wad.version = 1;
        assert!(matches!(wad.to_bytes(), Err(Error::Invalid(_))));
        wad.levels.truncate(1);
        wad.levels[0].index = 0;
        wad.levels[0].chunks[0].patch_offset = 1;
        assert!(matches!(wad.to_bytes(), Err(Error::Invalid(_))));
    }

    #[test]
    fn accepts_a_last_entry_that_is_2_bytes_short() {
        let bytes = sample().to_bytes().unwrap();
        assert_eq!(WadFile::parse(&bytes[..bytes.len() - 2]), Ok(sample()));
        assert_eq!(
            WadFile::parse(&bytes[..bytes.len() - 3]),
            Err(Error::OutOfBounds("directory"))
        );
    }

    #[test]
    fn rejects_chunks_that_go_back() {
        let mut bytes = sample().to_bytes().unwrap();
        bytes[HEADER_SIZE + 4..HEADER_SIZE + 8].copy_from_slice(&1_i32.to_be_bytes());
        assert_eq!(
            WadFile::parse(&bytes),
            Err(Error::Invalid("chunks overlap"))
        );
    }

    #[test]
    fn detects_a_wrong_checksum() {
        let mut bytes = sample().to_bytes().unwrap();
        bytes[HEADER_SIZE + 20] ^= 1;
        assert!(!has_valid_checksum(&bytes));
        assert!(!has_valid_checksum(&[]));
    }

    #[test]
    fn never_panics_on_damaged_files() {
        let bytes = sample().to_bytes().unwrap();
        for len in 0..bytes.len() {
            let _ = WadFile::parse(&bytes[..len]);
        }
        for position in 0..bytes.len() {
            for value in [0, 1, 0x7F, 0x80, 0xFF] {
                let mut damaged = bytes.clone();
                damaged[position] = value;
                let _ = WadFile::parse(&damaged);
            }
        }
    }
}
