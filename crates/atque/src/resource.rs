//! Resources: typed and numbered data such as pictures, sounds and text.
//!
//! Mac OS keeps them in the resource fork of a file, and files made for Windows
//! 95 in a WAD. Scenarios and images files come in both forms. See
//! `app/docs/content/en/design/resources.md` for the formats.

use crate::bytes::{array, slice};
use crate::wad::WadFile;
use crate::{Error, Result, Tag};

/// Size of the four numbers at the start of a fork.
const HEADER_SIZE: usize = 16;
/// Usual start of the data; the space before it is reserved for the system.
const DATA_OFFSET: usize = 256;
/// Size of the map before the type list.
const MAP_HEADER_SIZE: usize = 28;
const TYPE_ENTRY_SIZE: usize = 8;
const REFERENCE_SIZE: usize = 12;
/// Offsets of the data have 24 bits.
const MAX_DATA_SIZE: usize = 1 << 24;

/// A resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resource {
    /// Type of the data, such as `PICT`.
    pub kind: Tag,
    /// Number that is unique within the type.
    pub id: i16,
    /// Name in the encoding of the game, up to 255 bytes.
    pub name: Option<Vec<u8>>,
    /// Attributes for the Resource Manager of Mac OS. A WAD has none.
    pub attributes: u8,
    /// Unchanged contents.
    pub data: Vec<u8>,
}

/// Contents of a resource fork.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResourceFork {
    /// Attributes of the whole fork.
    pub attributes: u16,
    /// Resources, grouped by type if they were read from a file.
    pub resources: Vec<Resource>,
}

impl ResourceFork {
    /// Reads a resource fork. An empty one has no resources.
    ///
    /// # Errors
    ///
    /// [`Error::OutOfBounds`] or [`Error::Invalid`] if the fork is damaged.
    pub fn parse(fork: &[u8]) -> Result<Self> {
        let (attributes, resources) = Self::parse_in_place(fork)?;
        Ok(Self {
            attributes,
            resources: resources
                .into_iter()
                .map(|(_, resource)| resource)
                .collect(),
        })
    }

    /// Reads a resource fork like [`ResourceFork::parse`].
    ///
    /// # Returns
    ///
    /// The attributes, and the resources with the offset of their data in the
    /// fork.
    pub(crate) fn parse_in_place(fork: &[u8]) -> Result<(u16, Vec<(usize, Resource)>)> {
        if fork.is_empty() {
            return Ok((0, Vec::new()));
        }
        let data = part(fork, 0, 8, "resource data")?;
        let map = part(fork, 4, 12, "resource map")?;
        let u16_at = |offset| {
            array(map, offset, "resource map").map(|value| usize::from(u16::from_be_bytes(value)))
        };
        let types = u16_at(24)?;
        let names = u16_at(26)?;

        let mut remaining = data.len();
        let mut resources = Vec::new();
        for position in 0..count(u16_at(types)?) {
            let entry = types + 2 + position * TYPE_ENTRY_SIZE;
            let kind = Tag(array(map, entry, "resource map")?);
            let references = types + u16_at(entry + 6)?;
            for position in 0..count(u16_at(entry + 4)?) {
                let reference = slice(
                    map,
                    references + position * REFERENCE_SIZE,
                    REFERENCE_SIZE,
                    "resource map",
                )?;
                let contents = read_data(data, reference)?;
                // Shared data could make a small file fill the memory.
                remaining = remaining
                    .checked_sub(4 + contents.len())
                    .ok_or(Error::Invalid("resources overlap"))?;
                let resource = Resource {
                    kind,
                    id: i16::from_be_bytes(array(reference, 0, "resource map")?),
                    name: read_name(map, names, reference)?,
                    attributes: reference[4],
                    data: contents.to_vec(),
                };
                // The contents are a part of the fork.
                let offset = contents.as_ptr() as usize - fork.as_ptr() as usize;
                resources.push((offset, resource));
            }
        }

        let attributes = u16::from_be_bytes(array(map, 22, "resource map")?);
        Ok((attributes, resources))
    }

    /// Writes a resource fork, with the types in the order of their first use.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] if there is more than 16 MiB of data, or if there are
    /// too many or too long names or resources.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut groups: Vec<(Tag, Vec<&Resource>)> = Vec::new();
        for resource in &self.resources {
            match groups.iter_mut().find(|(kind, _)| *kind == resource.kind) {
                Some((_, group)) => group.push(resource),
                None => groups.push((resource.kind, vec![resource])),
            }
        }

        let mut data = Vec::new();
        let mut types = count_minus_one(groups.len()).to_vec();
        let mut references = Vec::new();
        let mut names = Vec::new();
        let types_size = 2 + groups.len() * TYPE_ENTRY_SIZE;
        for (kind, group) in &groups {
            types.extend(kind.0);
            types.extend(count_minus_one(group.len()));
            types.extend(to_i16(types_size + references.len(), "list of resources")?);
            for resource in group {
                references.extend(resource.id.to_be_bytes());
                references.extend(match &resource.name {
                    Some(_) => to_i16(names.len(), "list of resource names")?,
                    None => (-1_i16).to_be_bytes(),
                });
                if let Some(name) = &resource.name {
                    names.push(
                        u8::try_from(name.len()).map_err(|_| Error::TooLarge("resource name"))?,
                    );
                    names.extend(name);
                }

                let offset = data.len();
                if offset + 4 + resource.data.len() > MAX_DATA_SIZE {
                    return Err(Error::TooLarge("resource data"));
                }
                // Both fit in 24 bits because of the check above.
                references.push(resource.attributes);
                references.extend(&(offset as u32).to_be_bytes()[1..]);
                references.extend([0; 4]);
                data.extend((resource.data.len() as u32).to_be_bytes());
                data.extend(&resource.data);
            }
        }

        let names_offset = MAP_HEADER_SIZE + types.len() + references.len();
        let mut header = Vec::with_capacity(HEADER_SIZE);
        for value in [
            DATA_OFFSET,
            DATA_OFFSET + data.len(),
            data.len(),
            names_offset + names.len(),
        ] {
            header.extend((value as u32).to_be_bytes());
        }

        let mut out = header.clone();
        out.resize(DATA_OFFSET, 0);
        out.extend(data);
        out.extend(header);
        out.extend([0; 6]); // used by the system while the file is open
        out.extend(self.attributes.to_be_bytes());
        out.extend(to_i16(MAP_HEADER_SIZE, "resource map")?);
        out.extend(to_i16(names_offset, "list of resources")?);
        out.extend(types);
        out.extend(references);
        out.extend(names);
        Ok(out)
    }
}

/// Returns the resources stored in a WAD, as in files made for Windows 95.
///
/// They are the chunks of the directory entries that are not levels. The index
/// is the ID, and the name in the directory applies to all of its chunks.
pub fn from_wad(wad: &WadFile) -> Vec<Resource> {
    wad.levels
        .iter()
        .filter(|level| level.chunk(Tag::MAP_INFO).is_none())
        .flat_map(|level| {
            let name = level.name().filter(|name| !name.is_empty());
            level.chunks.iter().map(move |chunk| Resource {
                kind: chunk.tag,
                id: level.index,
                name: name.map(<[u8]>::to_vec),
                attributes: 0,
                data: chunk.data.clone(),
            })
        })
        .collect()
}

/// Returns the part whose offset and size are at the given places.
fn part<'a>(
    fork: &'a [u8],
    offset_at: usize,
    size_at: usize,
    what: &'static str,
) -> Result<&'a [u8]> {
    let number = |at| {
        usize::try_from(u32::from_be_bytes(array(fork, at, "resource header")?))
            .map_err(|_| Error::OutOfBounds(what))
    };
    slice(fork, number(offset_at)?, number(size_at)?, what)
}

/// Converts a stored count, which is one less than the number: -1 is none.
fn count(stored: usize) -> usize {
    if stored == 0xFFFF { 0 } else { stored + 1 }
}

/// Converts a number to the stored count. The offsets limit it to 16 bits.
fn count_minus_one(number: usize) -> [u8; 2] {
    (number as u16).wrapping_sub(1).to_be_bytes()
}

fn read_data<'a>(data: &'a [u8], reference: &[u8]) -> Result<&'a [u8]> {
    let [_, high, middle, low] = array(reference, 4, "resource map")?;
    let offset = u32::from_be_bytes([0, high, middle, low]) as usize;
    let len = usize::try_from(u32::from_be_bytes(array(data, offset, "resource")?))
        .map_err(|_| Error::OutOfBounds("resource"))?;
    slice(data, offset + 4, len, "resource")
}

fn read_name(map: &[u8], names: usize, reference: &[u8]) -> Result<Option<Vec<u8>>> {
    let offset = u16::from_be_bytes(array(reference, 2, "resource map")?);
    if offset == 0xFFFF {
        return Ok(None);
    }
    let offset = names + usize::from(offset);
    let [len] = array(map, offset, "resource name")?;
    slice(map, offset + 1, usize::from(len), "resource name").map(|name| Some(name.to_vec()))
}

/// The Resource Manager reads the offsets in the map as signed numbers.
fn to_i16(value: usize, what: &'static str) -> Result<[u8; 2]> {
    i16::try_from(value)
        .map(i16::to_be_bytes)
        .map_err(|_| Error::TooLarge(what))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wad::{Chunk, Level};

    fn resource(kind: &[u8; 4], id: i16, name: Option<&[u8]>, data: &[u8]) -> Resource {
        Resource {
            kind: Tag(*kind),
            id,
            name: name.map(<[u8]>::to_vec),
            attributes: 0x20,
            data: data.to_vec(),
        }
    }

    fn sample() -> ResourceFork {
        ResourceFork {
            attributes: 0x80,
            resources: vec![
                resource(b"PICT", 1600, Some(b"Logo"), &[1, 2, 3]),
                resource(b"PICT", -12, None, &[]),
                resource(b"TEXT", 1600, Some(b""), b"abc"),
            ],
        }
    }

    #[test]
    fn restores_what_it_wrote() {
        let bytes = sample().to_bytes().unwrap();
        assert_eq!(ResourceFork::parse(&bytes), Ok(sample()));
    }

    #[test]
    fn supports_a_fork_without_resources() {
        let empty = ResourceFork::default();
        assert_eq!(ResourceFork::parse(&[]), Ok(empty.clone()));
        let bytes = empty.to_bytes().unwrap();
        assert_eq!(bytes.len(), 256 + 30);
        assert_eq!(ResourceFork::parse(&bytes), Ok(empty));
    }

    #[test]
    fn groups_resources_by_type() {
        let mut fork = sample();
        fork.resources.swap(1, 2);
        let bytes = fork.to_bytes().unwrap();
        assert_eq!(ResourceFork::parse(&bytes), Ok(sample()));
    }

    #[test]
    fn follows_the_offsets_of_the_references() {
        // Swap the references of the two PICTs with the one of the TEXT.
        let mut bytes = sample().to_bytes().unwrap();
        let types = 256 + 4 * 3 + 6 + MAP_HEADER_SIZE;
        let references = types + 2 + 2 * TYPE_ENTRY_SIZE;
        bytes[references..references + 3 * REFERENCE_SIZE].rotate_right(REFERENCE_SIZE);
        let start = (2 + 2 * TYPE_ENTRY_SIZE) as u16;
        bytes[types + 2 + 6..types + 2 + 8]
            .copy_from_slice(&(start + REFERENCE_SIZE as u16).to_be_bytes());
        bytes[types + 10 + 6..types + 10 + 8].copy_from_slice(&start.to_be_bytes());
        assert_eq!(ResourceFork::parse(&bytes), Ok(sample()));
    }

    #[test]
    fn rejects_what_does_not_fit() {
        let fork = |resources| ResourceFork {
            attributes: 0,
            resources,
        };
        let long_name = fork(vec![resource(b"TEXT", 0, Some(&[b'a'; 256]), &[])]);
        assert_eq!(long_name.to_bytes(), Err(Error::TooLarge("resource name")));

        let most = MAX_DATA_SIZE - 4;
        assert!(
            fork(vec![resource(b"PICT", 0, None, &vec![0; most])])
                .to_bytes()
                .is_ok()
        );
        let too_much = fork(vec![resource(b"PICT", 0, None, &vec![0; most + 1])]);
        assert_eq!(too_much.to_bytes(), Err(Error::TooLarge("resource data")));

        let too_many = fork(
            (0..3000)
                .map(|id| resource(b"TEXT", id, None, &[]))
                .collect(),
        );
        assert_eq!(
            too_many.to_bytes(),
            Err(Error::TooLarge("list of resources"))
        );
    }

    #[test]
    fn rejects_shared_data() {
        let mut bytes = sample().to_bytes().unwrap();
        // Point the second reference at the data of the first.
        let second = 256 + 18 + MAP_HEADER_SIZE + 2 + 2 * TYPE_ENTRY_SIZE + REFERENCE_SIZE;
        bytes[second + 7] = 0;
        assert_eq!(
            ResourceFork::parse(&bytes),
            Err(Error::Invalid("resources overlap"))
        );
    }

    #[test]
    fn never_panics_on_damaged_forks() {
        let bytes = sample().to_bytes().unwrap();
        for len in 0..bytes.len() {
            let _ = ResourceFork::parse(&bytes[..len]);
        }
        for position in 0..bytes.len() {
            for value in [0, 1, 0x7F, 0x80, 0xFF] {
                let mut damaged = bytes.clone();
                damaged[position] = value;
                let _ = ResourceFork::parse(&damaged);
            }
        }
    }

    #[test]
    fn finds_resources_in_a_wad() {
        let mut named = vec![0; 74];
        named[8..12].copy_from_slice(b"Logo");
        let level = |index, directory_data, tags: &[&[u8; 4]]| Level {
            index,
            directory_data,
            chunks: tags
                .iter()
                .map(|&&tag| Chunk::new(Tag(tag), vec![1]))
                .collect(),
        };
        let wad = WadFile {
            levels: vec![
                level(0, vec![0; 74], &[b"Minf", b"term"]),
                level(1600, named, &[b"PICT", b"clut"]),
                level(1700, vec![0; 74], &[b"snd "]),
            ],
            ..WadFile::default()
        };
        let found: Vec<_> = from_wad(&wad)
            .into_iter()
            .map(|resource| (resource.kind.0, resource.id, resource.name))
            .collect();
        assert_eq!(
            found,
            [
                (*b"PICT", 1600, Some(b"Logo".to_vec())),
                (*b"clut", 1600, Some(b"Logo".to_vec())),
                (*b"snd ", 1700, None),
            ]
        );
    }
}
