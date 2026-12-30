//! The parts of a level that become separate files.

use super::names::{decode_for_file, sanitize};
use crate::bytes::{array, slice};
use crate::encoding::TextEncoding;
use crate::wad::{Chunk, Level};
use crate::{Error, Result, Tag};

/// Chunks of a physics model.
pub(super) const PHYSICS: [Tag; 5] = [
    Tag(*b"MNpx"),
    Tag(*b"FXpx"),
    Tag(*b"PRpx"),
    Tag(*b"PXpx"),
    Tag(*b"WPpx"),
];
/// Shapes and sounds patches, with the extensions of their files.
pub(super) const PATCHES: [(Tag, &str); 2] = [(Tag(*b"ShPa"), "ShPa"), (Tag(*b"SnPa"), "SnPa")];
/// Scripts, with the extensions of their files.
pub(super) const SCRIPTS: [(Tag, &str); 2] = [(Tag(*b"LUAS"), "lua"), (Tag(*b"MMLS"), "mml")];

/// Usual order of the chunks in a level. Others follow, sorted by their tags.
const ORDER: [&[u8; 4]; 23] = [
    b"PNTS", b"LINS", b"POLY", b"SIDS", b"LITE", b"NOTE", b"OBJS", b"Minf", b"plac", b"medi",
    b"ambi", b"bonk", b"iidx", b"EPNT", b"PLAT", b"term", b"MNpx", b"FXpx", b"PRpx", b"PXpx",
    b"WPpx", b"ShPa", b"SnPa",
];

/// Size of a name field, including the NUL.
pub(super) const NAME_SIZE: usize = 66;
/// Size of a script header.
const SCRIPT_HEADER_SIZE: usize = 74;

/// Returns the place of a chunk in the usual order.
pub(super) fn rank(tag: Tag) -> (usize, Tag) {
    let position = ORDER.iter().position(|&known| *known == tag.0);
    (position.unwrap_or(ORDER.len()), tag)
}

/// Replaces the first chunk with the tag, or adds it in the usual order.
pub(super) fn set_chunk(level: &mut Level, tag: Tag, data: Vec<u8>) {
    if let Some(chunk) = level.chunks.iter_mut().find(|chunk| chunk.tag == tag) {
        chunk.data = data;
        return;
    }
    let position = level
        .chunks
        .iter()
        .position(|chunk| rank(chunk.tag) > rank(tag))
        .unwrap_or(level.chunks.len());
    level.chunks.insert(position, Chunk::new(tag, data));
}

/// Tells whether exactly one chunk has the tag, so that a file can replace it.
pub(super) fn has_one(level: &Level, tag: Tag) -> bool {
    level.chunks.iter().filter(|chunk| chunk.tag == tag).count() == 1
}

/// Returns the bytes before the first NUL.
pub(super) fn until_nul(field: &[u8]) -> &[u8] {
    field.split(|&byte| byte == 0).next().unwrap_or_default()
}

/// Fills a name field with NULs.
///
/// # Errors
///
/// [`Error::TooLarge`] if the name does not fit with a NUL at the end.
pub(super) fn name_field(name: &[u8]) -> Result<[u8; NAME_SIZE]> {
    let mut field = [0; NAME_SIZE];
    if name.len() >= NAME_SIZE {
        return Err(Error::TooLarge("name of more than 65 bytes"));
    }
    field[..name.len()].copy_from_slice(name);
    Ok(field)
}

/// Returns the level name in a `Minf` chunk.
pub(super) fn name_in_map_info(map_info: &[u8]) -> Result<&[u8]> {
    Ok(until_nul(slice(map_info, 18, NAME_SIZE, "map info")?))
}

/// Makes the level data of the directory from a `Minf` chunk.
///
/// # Arguments
///
/// * `map_info` - Data of the chunk.
/// * `name` - Name in the level selection.
pub(super) fn directory_data(map_info: &[u8], name: &[u8]) -> Result<Vec<u8>> {
    let mut data = Vec::with_capacity(8 + NAME_SIZE);
    data.extend(slice(map_info, 6, 4, "map info")?);
    data.extend(slice(map_info, 84, 4, "map info")?);
    data.extend(name_field(name)?);
    Ok(data)
}

/// A script in a `LUAS` or `MMLS` chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Script {
    pub name: Vec<u8>,
    pub data: Vec<u8>,
}

/// Reads the scripts of a chunk.
pub(super) fn read_scripts(chunk: &[u8]) -> Result<Vec<Script>> {
    const PART: &str = "script";
    let count = u16::from_be_bytes(array(chunk, 0, PART)?);
    let mut position = 2;
    let mut scripts = Vec::new();
    for _ in 0..count {
        let header = slice(chunk, position, SCRIPT_HEADER_SIZE, PART)?;
        let length = crate::bytes::size(header, 70, PART)?;
        position += SCRIPT_HEADER_SIZE;
        scripts.push(Script {
            name: until_nul(&header[4..70]).to_vec(),
            data: slice(chunk, position, length, PART)?.to_vec(),
        });
        position += length;
    }
    Ok(scripts)
}

/// Writes scripts to a chunk.
pub(super) fn write_scripts(scripts: &[Script]) -> Result<Vec<u8>> {
    let count = u16::try_from(scripts.len()).map_err(|_| Error::TooLarge("number of scripts"))?;
    let mut chunk = count.to_be_bytes().to_vec();
    for script in scripts {
        let length = i32::try_from(script.data.len()).map_err(|_| Error::TooLarge("script"))?;
        chunk.extend([0; 4]);
        chunk.extend(name_field(&script.name)?);
        chunk.extend(length.to_be_bytes());
        chunk.extend(&script.data);
    }
    Ok(chunk)
}

/// Returns the names, without extension, and contents of the files for scripts.
///
/// # Errors
///
/// Fails if two scripts would have the same file on some file systems.
pub(super) fn script_files(
    scripts: Vec<Script>,
    encoding: TextEncoding,
) -> Result<Vec<(String, Vec<u8>)>> {
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for script in scripts {
        let name = sanitize(&decode_for_file(&script.name, encoding)?, "script");
        if files
            .iter()
            .any(|(other, _)| other.to_lowercase() == name.to_lowercase())
        {
            return Err(Error::Invalid("two scripts with the same name"));
        }
        files.push((name, script.data));
    }
    files.sort_by_cached_key(|(name, _)| name.to_lowercase());
    Ok(files)
}
