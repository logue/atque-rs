//! Splits a scenario file.

use std::collections::BTreeMap;

use super::level::{
    NAME_SIZE, PATCHES, PHYSICS, SCRIPTS, directory_data, has_one, name_in_map_info, read_scripts,
    script_files,
};
use super::names::{decode_for_file, sanitize, without_cut_character};
use super::resources::{TEXT, WAD_TEXT, to_file};
use super::settings::{Placement, SETTINGS_FILE, Settings};
use super::{
    DATA_FILE, Files, LEVEL_NAMES_FILE, MML_ID, PictureMode, RESOURCES_FOLDER, Split, Warning,
    WarningKind, Warnings, choose_encoding,
};
use crate::encoding::TextEncoding;
use crate::macbinary::MacBinary;
use crate::resource::{Resource, ResourceFork, from_wad};
use crate::wad::{Level, WadFile};
use crate::{Error, Result, Tag, terminal};

/// Splits a scenario into editable files.
///
/// Images files, and other files with resources, can be split too.
///
/// # Arguments
///
/// * `file` - The scenario, a MacBinary file or a bare WAD.
/// * `encoding` - Encoding of its text. `None` tells Shift_JIS and UTF-8
///   apart; Mac OS Roman must be given.
///
/// # Returns
///
/// The files, and warnings about parts that could not be converted.
///
/// # Errors
///
/// Fails if the file is damaged.
pub fn split(file: &[u8], encoding: Option<TextEncoding>) -> Result<Split> {
    let container = MacBinary::parse(file)?;
    let (data_fork, resource_fork) = container.as_ref().map_or((file, &[][..]), |container| {
        (&container.data_fork, &container.resource_fork)
    });
    let wad = read_map(data_fork)?;
    let mut resources = ResourceFork::parse(resource_fork)?.resources;
    resources.extend(wad.iter().flat_map(from_wad));
    let levels = wad.as_ref().map_or(&[][..], |wad| &wad.levels);
    let (encoding, warning) = find_encoding(encoding, levels, &resources);

    let mut splitter = Splitter {
        files: Files::new(),
        warnings: Warnings::default(),
        encoding,
        level_names: String::new(),
        cinemascope: Vec::new(),
        has_embedded: false,
    };
    splitter.warnings.0.extend(warning);
    for level in levels {
        if let Some(map_info) = level.chunk(Tag::MAP_INFO) {
            splitter.add_level(level, map_info)?;
        }
    }
    if !splitter.level_names.is_empty() {
        let names = std::mem::take(&mut splitter.level_names).into_bytes();
        splitter.add(LEVEL_NAMES_FILE.to_owned(), names)?;
    }
    if wad.is_none() && !data_fork.is_empty() {
        splitter.warnings.add(DATA_FILE, WarningKind::NotAMap);
        splitter.add(DATA_FILE.to_owned(), data_fork.to_vec())?;
    }
    let placement = if container.is_some() {
        Placement::Fork
    } else {
        Placement::Wad
    };
    splitter.add_resources(&resources, placement)?;

    let mac_code = |code: [u8; 4]| TextEncoding::MacRoman.decode(&code).ok();
    let settings = Settings {
        encoding: Some(encoding),
        resources: Some(placement),
        pictures: splitter.has_embedded.then_some(PictureMode::Embed),
        name: match (&wad, &container) {
            (Some(wad), _) => encoding
                .decode(super::level::until_nul(&wad.file_name))
                .ok(),
            (None, Some(container)) => encoding.decode(&container.name).ok(),
            (None, None) => None,
        }
        .filter(|name| !name.contains(['\r', '\n'])),
        file_type: container.as_ref().and_then(|file| mac_code(file.file_type)),
        creator: container.as_ref().and_then(|file| mac_code(file.creator)),
        cinemascope: std::mem::take(&mut splitter.cinemascope),
    };
    splitter.add(SETTINGS_FILE.to_owned(), settings.to_text().into_bytes())?;

    Ok(Split {
        files: splitter.files,
        warnings: splitter.warnings.0,
    })
}

/// Reads the data fork as a map or an images file.
///
/// # Returns
///
/// `None` if it is something else.
pub(super) fn read_map(data_fork: &[u8]) -> Result<Option<WadFile>> {
    // Version 1 and later with the data version of Marathon 2.
    let is_map = matches!(data_fork, [0, 1 | 2 | 4, 0, 1, ..]);
    if !is_map {
        return Ok(None);
    }
    let wad = WadFile::parse(data_fork)?;
    Ok((!wad.levels.is_empty()).then_some(wad))
}

/// Returns the encoding for the text of a scenario file.
///
/// # Arguments
///
/// * `option` - The encoding that the user asks for.
/// * `levels` - Entries of the WAD.
/// * `resources` - Resources of both forks.
///
/// # Returns
///
/// The encoding of the option, the comment in the MML, or a guess; and a
/// warning with the path that the MML has in a scenario folder.
pub(super) fn find_encoding(
    option: Option<TextEncoding>,
    levels: &[Level],
    resources: &[Resource],
) -> (TextEncoding, Option<Warning>) {
    let mml = resources
        .iter()
        .find(|resource| [TEXT, WAD_TEXT].contains(&resource.kind) && resource.id == MML_ID)
        .map(|resource| resource.data.as_slice());
    let (encoding, kind) = choose_encoding(option, mml);
    let warning = kind.map(|kind| Warning {
        path: format!("{RESOURCES_FOLDER}/TEXT/{MML_ID:05}.txt"),
        kind,
    });
    let encoding = encoding.unwrap_or_else(|| detect(levels, resources));
    (encoding, warning)
}

/// Guesses the encoding from all texts.
fn detect(levels: &[Level], resources: &[Resource]) -> TextEncoding {
    let terminals: Vec<_> = levels
        .iter()
        .filter(|level| level.chunk(Tag::MAP_INFO).is_some())
        .filter_map(|level| terminal::raw_texts(level.chunk(Tag::TERMINAL)?).ok())
        .flatten()
        .collect();
    let names = levels.iter().filter_map(Level::name);
    let texts = resources
        .iter()
        .filter(|resource| [TEXT, WAD_TEXT, Tag::TERMINAL].contains(&resource.kind))
        .map(|resource| resource.data.as_slice());
    TextEncoding::detect(
        terminals
            .iter()
            .map(Vec::as_slice)
            .chain(names)
            .chain(texts),
    )
}

struct Splitter {
    files: Files,
    warnings: Warnings,
    encoding: TextEncoding,
    /// Content of the file with the names in the level selection.
    level_names: String,
    /// Numbers of the pictures with twice the width of their frame.
    cinemascope: Vec<i16>,
    /// Whether a picture is an embedded PNG file.
    has_embedded: bool,
}

impl Splitter {
    fn add(&mut self, path: String, data: Vec<u8>) -> Result<()> {
        match self.files.insert(path, data) {
            None => Ok(()),
            Some(_) => Err(Error::Invalid("two parts with the same type and number")),
        }
    }

    fn add_level(&mut self, level: &Level, map_info: &[u8]) -> Result<()> {
        let name = name_in_map_info(map_info)?;
        let stored_name = level.name().unwrap_or(name);
        let selection_name = without_cut_character(stored_name, self.encoding);
        let folder = format!(
            "{:02} {}",
            level.index,
            sanitize(
                &decode_for_file(selection_name, self.encoding)?,
                "Unnamed Level"
            )
        );
        let file_name = sanitize(&decode_for_file(name, self.encoding)?, "Unnamed Level");
        let base = format!("{folder}/{file_name}");

        if selection_name != stored_name {
            let kind = WarningKind::Lost("the incomplete character at the end of the name");
            self.warnings.add(&folder, kind);
        }
        if selection_name != name {
            match super::to_editable(selection_name, self.encoding) {
                Ok(name) if !name.contains(['\r', '\n']) => {
                    self.level_names
                        .push_str(&format!("{} {name}\n", level.index));
                }
                _ => self.warnings.add(
                    &folder,
                    WarningKind::Lost("the name in the level selection"),
                ),
            }
        }
        if let Some(stored) = level.directory_data.get(..8)
            && stored != &directory_data(map_info, &[])?[..8]
        {
            self.warnings
                .add(&folder, WarningKind::Lost("flags in the directory"));
        }

        let mut rest = level.clone();
        if PHYSICS.iter().all(|&tag| has_one(level, tag)) {
            let is_physics = |tag: Tag| PHYSICS.contains(&tag);
            let physics = level.chunks.iter().filter(|chunk| is_physics(chunk.tag));
            let physics = Level {
                chunks: physics.cloned().collect(),
                ..Level::default()
            };
            rest.chunks.retain(|chunk| !is_physics(chunk.tag));
            self.add(format!("{base}.phyA"), single_level(physics, name, 0)?)?;
        }
        for (tag, extension) in PATCHES {
            if has_one(level, tag)
                && let Some(data) = level.chunk(tag)
            {
                rest.chunks.retain(|chunk| chunk.tag != tag);
                self.add(format!("{base}.{extension}"), data.to_vec())?;
            }
        }
        // The .sceA file keeps the terminals and scripts too. A merge uses them
        // if the files have not changed.
        if let Some(chunk) = level.chunk(Tag::TERMINAL) {
            let path = format!("{base}.term.txt");
            match terminal::to_text(chunk, self.encoding) {
                Ok(text) => {
                    if !text.incomplete.is_empty() {
                        let kind = WarningKind::IncompleteTerminals(text.incomplete);
                        self.warnings.add(&path, kind);
                    }
                    self.add(path, text.text.into_bytes())?;
                }
                Err(error) => self.warnings.add(path, WarningKind::NotConverted(error)),
            }
        }
        for (tag, extension) in SCRIPTS {
            let Some(chunk) = level.chunk(tag) else {
                continue;
            };
            match read_scripts(chunk).and_then(|scripts| script_files(scripts, self.encoding)) {
                Ok(scripts) => {
                    for (name, data) in scripts {
                        self.add(format!("{folder}/{name}.{extension}"), data)?;
                    }
                }
                Err(error) => self
                    .warnings
                    .add(format!("{base}.sceA"), WarningKind::NotConverted(error)),
            }
        }
        rest.index = 0;
        rest.directory_data.clear();
        self.add(format!("{base}.sceA"), single_level(rest, name, 1)?)
    }

    fn add_resources(&mut self, resources: &[Resource], placement: Placement) -> Result<()> {
        let mut names: BTreeMap<String, BTreeMap<i16, String>> = BTreeMap::new();
        for resource in resources {
            let file = to_file(resource.kind, &resource.data, placement, self.encoding);
            let folder = format!("{RESOURCES_FOLDER}/{}", file.folder);
            let path = format!("{folder}/{:05}.{}", resource.id, file.extension);
            if let Some(error) = file.error {
                self.warnings.add(&path, WarningKind::NotConverted(error));
            }
            self.has_embedded |= file.picture_mode == PictureMode::Embed;
            if file.cinemascope {
                self.cinemascope.push(resource.id);
            }
            if let Some(name) = &resource.name {
                match super::to_editable(name, self.encoding) {
                    Ok(name) if !name.contains(['\r', '\n']) => {
                        names.entry(folder).or_default().insert(resource.id, name);
                    }
                    _ => self
                        .warnings
                        .add(&path, WarningKind::Lost("the name of the resource")),
                }
            }
            self.add(path, file.data)?;
        }
        for (folder, names) in names {
            let text: String = names
                .iter()
                .map(|(id, name)| format!("{id:05} {name}\n"))
                .collect();
            self.add(
                format!("{folder}/{}", super::merge::NAMES_FILE),
                text.into_bytes(),
            )?;
        }
        Ok(())
    }
}

/// Writes a WAD file with one level.
fn single_level(level: Level, name: &[u8], data_version: i16) -> Result<Vec<u8>> {
    let mut file_name = [0; 64];
    // One byte stays free for the NUL.
    let length = name.len().min(NAME_SIZE.min(file_name.len()) - 1);
    file_name[..length].copy_from_slice(&name[..length]);
    WadFile {
        version: 2,
        data_version,
        file_name,
        parent_checksum: 0,
        levels: vec![level],
    }
    .to_bytes()
}
