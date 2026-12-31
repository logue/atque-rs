//! Edits the terminals of a scenario file without a scenario folder.

use std::collections::BTreeMap;

use super::level::{name_in_map_info, set_chunk};
use super::names::{decode_for_file, without_cut_character};
use super::resources::PICTURE;
use super::split::{find_encoding, read_map};
use super::{PICTURE_OFFSETS, PictureImage, Warning, fill_terminals, pictures_beside_text};
use crate::encoding::TextEncoding;
use crate::macbinary::{MacBinary, replace_forks};
use crate::picture;
use crate::resource::{Resource, ResourceFork, from_wad};
use crate::terminal::{self, TerminalLayout, TerminalText};
use crate::wad::{Level, WadFile};
use crate::{Error, Result, Tag};

/// A level of a [`ScenarioFile`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelInfo {
    /// Number of the level, counted from 0.
    pub index: i16,
    /// Name in the level selection.
    pub name: String,
    /// Whether the level has terminals.
    pub has_terminals: bool,
}

/// A scenario file whose terminals can be edited in place.
///
/// Nothing but the edited terminals changes: other levels, chunks and
/// resources, and terminals whose text stays the same, keep their bytes.
///
/// The only exception are pictures that are 614 pixels wide. They are made to
/// cover the whole terminal, but Aleph One shrinks them if a tool has lost the
/// narrow frame. Writing the file restores that frame.
///
/// # Examples
///
/// ```no_run
/// use atque::scenario::ScenarioFile;
///
/// # let bytes = Vec::new();
/// let mut scenario = ScenarioFile::open(bytes, None)?;
/// let text = scenario.terminals(0)?.text;
/// scenario.set_terminals(0, &text.replace("#INFOMATION", "#INFORMATION"))?;
/// let bytes = scenario.to_bytes()?;
/// # Ok::<(), atque::Error>(())
/// ```
#[derive(Debug, Clone)]
pub struct ScenarioFile {
    /// The file as it was opened.
    file: Vec<u8>,
    /// Whether the file is MacBinary, not a bare WAD.
    in_container: bool,
    /// The levels as they were opened.
    wad: WadFile,
    /// Pictures in the resource fork. Others are in the WAD.
    pictures: Vec<Resource>,
    encoding: TextEncoding,
    warning: Option<Warning>,
    /// New `term` chunks by level. Those equal to the original are left out.
    edits: BTreeMap<i16, Vec<u8>>,
}

impl ScenarioFile {
    /// Opens a scenario.
    ///
    /// # Arguments
    ///
    /// * `file` - The scenario, a MacBinary file or a bare WAD.
    /// * `encoding` - Encoding of its text. `None` chooses it like
    ///   [`split`](super::split).
    ///
    /// # Errors
    ///
    /// Fails if the file is damaged, or is not a map for Marathon 2 or later.
    pub fn open(file: Vec<u8>, encoding: Option<TextEncoding>) -> Result<Self> {
        let container = MacBinary::parse(&file)?;
        let (data_fork, resource_fork) = container
            .as_ref()
            .map_or((&file[..], &[][..]), |container| {
                (&container.data_fork, &container.resource_fork)
            });
        let not_a_map = Error::Invalid("not a map for Marathon 2 or later");
        let wad = read_map(data_fork)?.ok_or(not_a_map.clone())?;
        let mut indexes: Vec<_> = maps(&wad).map(|(level, _)| level.index).collect();
        if indexes.is_empty() {
            return Err(not_a_map);
        }
        indexes.sort_unstable();
        if indexes.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(Error::Invalid("two levels with the same number"));
        }

        let mut resources = ResourceFork::parse(resource_fork)?.resources;
        let fork_count = resources.len();
        resources.extend(from_wad(&wad));
        let (encoding, warning) = find_encoding(encoding, &wad.levels, &resources);
        resources.truncate(fork_count);
        resources.retain(|resource| resource.kind == PICTURE);
        Ok(Self {
            in_container: container.is_some(),
            file,
            wad,
            pictures: resources,
            encoding,
            warning,
            edits: BTreeMap::new(),
        })
    }

    /// Returns the encoding of the text in the file.
    pub fn encoding(&self) -> TextEncoding {
        self.encoding
    }

    /// Returns a problem with the encoding that the scenario declares.
    pub fn warning(&self) -> Option<&Warning> {
        self.warning.as_ref()
    }

    /// Returns the levels in the order of the file.
    pub fn levels(&self) -> Vec<LevelInfo> {
        maps(&self.wad)
            .map(|(level, map_info)| {
                let name = level
                    .name()
                    .or_else(|| name_in_map_info(map_info).ok())
                    .unwrap_or_default();
                let name = without_cut_character(name, self.encoding);
                LevelInfo {
                    index: level.index,
                    // A name in another encoding must not hide the level.
                    name: decode_for_file(name, self.encoding)
                        .unwrap_or_else(|_| String::from_utf8_lossy(name).into_owned()),
                    has_terminals: self.chunk(level).is_some_and(|chunk| !chunk.is_empty()),
                }
            })
            .collect()
    }

    /// Returns the terminals of a level, with the edits so far.
    ///
    /// # Arguments
    ///
    /// * `index` - Number of the level.
    ///
    /// # Returns
    ///
    /// The text in the format of the `.term.txt` files. It is empty if the
    /// level has no terminals.
    ///
    /// # Errors
    ///
    /// Fails if there is no such level, or like [`terminal::to_text`].
    pub fn terminals(&self, index: i16) -> Result<TerminalText> {
        let chunk = self.chunk(self.level(index)?).unwrap_or_default();
        terminal::to_text(chunk, self.encoding)
    }

    /// Returns what the terminals of a level show, with the edits so far.
    ///
    /// # Arguments
    ///
    /// * `index` - Number of the level.
    ///
    /// # Errors
    ///
    /// Fails if there is no such level, or like [`terminal::layout`].
    pub fn terminal_layout(&self, index: i16) -> Result<Vec<TerminalLayout>> {
        let chunk = self.chunk(self.level(index)?).unwrap_or_default();
        terminal::layout(chunk, self.encoding)
    }

    /// Returns a picture that a terminal shows.
    ///
    /// Like Aleph One, this prefers the versions with more colors, whose numbers
    /// are 20000 or 10000 higher.
    ///
    /// # Arguments
    ///
    /// * `id` - Number of the picture, as in `#PICT 10007`.
    ///
    /// # Returns
    ///
    /// The picture, or `None` if the scenario file does not have it. Aleph One
    /// then looks for it in plugins and the shapes file.
    ///
    /// # Errors
    ///
    /// Fails if the picture is damaged, or is not a single bitmap.
    pub fn picture(&self, id: i16) -> Result<Option<PictureImage>> {
        PICTURE_OFFSETS
            .into_iter()
            .filter_map(|offset| self.picture_resource(id.checked_add(offset)?))
            .next()
            .map(picture::to_image)
            .transpose()
    }

    /// Finds the data of a picture by its exact number.
    fn picture_resource(&self, id: i16) -> Option<&[u8]> {
        let in_fork = self.pictures.iter().find(|resource| resource.id == id);
        in_fork
            .map(|resource| resource.data.as_slice())
            .or_else(|| {
                // Some levels share their entry with a picture of the same number.
                let mut entries = self.wad.levels.iter();
                entries.find(|entry| entry.index == id)?.chunk(PICTURE)
            })
    }

    /// Replaces the terminals of a level.
    ///
    /// Terminals whose text is the same as in the opened file get their
    /// original bytes, also after they were edited in between.
    ///
    /// # Arguments
    ///
    /// * `index` - Number of the level.
    /// * `text` - All terminals of the level, in the format of the `.term.txt`
    ///   files.
    ///
    /// # Errors
    ///
    /// Fails if there is no such level, or like [`terminal::update`]. The
    /// terminals stay as they were then. Use
    /// [`lint::check_text`](crate::lint::check_text) to find all mistakes.
    pub fn set_terminals(&mut self, index: i16, text: &str) -> Result<()> {
        let original = self.level(index)?.chunk(Tag::TERMINAL);
        let chunk = terminal::update(original.unwrap_or_default(), text, self.encoding)?;
        // A level without terminals does not need an empty chunk.
        if chunk == original.unwrap_or_default() {
            self.edits.remove(&index);
        } else {
            self.edits.insert(index, chunk);
        }
        Ok(())
    }

    /// Returns whether the terminals differ from the opened file.
    pub fn is_changed(&self) -> bool {
        !self.edits.is_empty()
    }

    /// Writes the scenario file.
    ///
    /// # Returns
    ///
    /// The file in the container that it was opened from. Without changes, these
    /// are the bytes of the opened file, unless a picture needs its frame.
    ///
    /// # Errors
    ///
    /// [`Error::TooLarge`] if the file exceeds the limits of the format.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut wad = self.wad.clone();
        for level in &mut wad.levels {
            // Resources can have the number of a level, but no map info.
            if level.chunk(Tag::MAP_INFO).is_some()
                && let Some(chunk) = self.edits.get(&level.index)
            {
                set_chunk(level, Tag::TERMINAL, chunk.clone());
            }
        }
        let terminals = maps(&wad).filter_map(|(level, _)| level.chunk(Tag::TERMINAL));
        let ids = pictures_beside_text(terminals);
        let mut has_new_frame = fill_terminals(&mut wad.levels, &ids);

        let container = if self.in_container {
            MacBinary::parse(&self.file)?
        } else {
            None
        };
        let mut fork = container.map_or_else(Vec::new, |container| container.resource_fork);
        for (offset, resource) in ResourceFork::parse_in_place(&fork)?.1 {
            let end = offset + resource.data.len();
            let mut data = resource.data;
            if resource.kind == PICTURE
                && ids.contains(&resource.id)
                && picture::fill_terminal(&mut data)
                // An embedded PNG file, which only a merge converts.
                && data.len() == end - offset
            {
                fork[offset..end].copy_from_slice(&data);
                has_new_frame = true;
            }
        }

        if !self.is_changed() && !has_new_frame {
            return Ok(self.file.clone());
        }
        let data_fork = wad.to_bytes()?;
        if self.in_container {
            replace_forks(&self.file, &data_fork, &fork)
        } else {
            Ok(data_fork)
        }
    }

    /// Finds a level by its number.
    fn level(&self, index: i16) -> Result<&Level> {
        maps(&self.wad)
            .map(|(level, _)| level)
            .find(|level| level.index == index)
            .ok_or(Error::Invalid("no level with this number"))
    }

    /// Returns the current `term` chunk of a level.
    fn chunk<'a>(&'a self, level: &'a Level) -> Option<&'a [u8]> {
        let edit = self.edits.get(&level.index).map(Vec::as_slice);
        edit.or_else(|| level.chunk(Tag::TERMINAL))
    }
}

/// Returns the levels, without the resources in the WAD, and their map info.
fn maps(wad: &WadFile) -> impl Iterator<Item = (&Level, &[u8])> {
    wad.levels
        .iter()
        .filter_map(|level| Some((level, level.chunk(Tag::MAP_INFO)?)))
}
