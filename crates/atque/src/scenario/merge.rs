//! Merges a scenario folder.

use std::collections::BTreeMap;

use super::level::{
    PATCHES, PHYSICS, SCRIPTS, Script, directory_data, name_field, name_in_map_info, rank,
    read_scripts, script_files, set_chunk, write_scripts,
};
use super::names::{Names, leading_number, parse_list};
use super::resources::{COLOR_TABLE, Kind, PICTURE, from_file, kind_of_folder, text_type};
use super::settings::{Placement, SETTINGS_FILE, Settings};
use super::{
    DATA_FILE, Files, LEVEL_NAMES_FILE, MergeOptions, Merged, RESOURCES_FOLDER, WarningKind,
    Warnings, at, folder_encoding, read_text,
};
use crate::encoding::TextEncoding;
use crate::macbinary::MacBinary;
use crate::picture::{self, clut};
use crate::resource::{Resource, ResourceFork};
use crate::wad::{Chunk, Level, WadFile};
use crate::{Error, Result, Tag, terminal};

/// Names of the resources in the same folder.
pub(super) const NAMES_FILE: &str = "Resource Names.txt";

/// Largest shapes or sounds patch that the game accepts.
const MAX_PATCH_SIZE: usize = 4 << 20;
/// Name in the scenario file if the settings have none.
const DEFAULT_NAME: &str = "Scenario";

/// Merges the files of a scenario folder.
///
/// # Arguments
///
/// * `files` - All files in the folder. Hidden ones are skipped.
/// * `options` - How to write the scenario.
///
/// # Returns
///
/// The scenario file, and warnings about files that were not used.
///
/// # Errors
///
/// [`Error::File`] with the path of the file that cannot be merged.
pub fn merge(files: &Files, options: MergeOptions) -> Result<Merged> {
    let settings = Settings::of(files)?;
    let (encoding, warning) = folder_encoding(files, &settings, options.encoding);
    let mut warnings = Warnings::default();
    warnings.0.extend(warning);
    let folder = Folder::sort(files, &mut warnings)?;

    let mut levels = BTreeMap::new();
    for (index, (path, files)) in &folder.levels {
        levels.insert(
            *index,
            at_level(path, files, *index, encoding, &mut warnings)?,
        );
    }
    if let Some(data) = files.get(LEVEL_NAMES_FILE) {
        at(LEVEL_NAMES_FILE, rename_levels(&mut levels, data, encoding))?;
    }
    let mut resources = read_resources(
        &folder.resources,
        &settings,
        options,
        encoding,
        &mut warnings,
    )?;
    let terminals = levels
        .values()
        .filter_map(|level| level.chunk(Tag::TERMINAL));
    let beside_text = super::pictures_beside_text(terminals);
    super::fill_terminals(levels.values_mut(), &beside_text);
    for resource in &mut resources {
        if matches!(resource.kind, Kind::Fixed(PICTURE)) && beside_text.contains(&resource.id) {
            picture::fill_terminal(&mut resource.data);
        }
    }

    let name = settings.name.as_deref().unwrap_or(DEFAULT_NAME);
    let name = at(SETTINGS_FILE, encoding.encode(name))?;
    let container = |data_fork, resource_fork| {
        let code = |code: &Option<String>, default| match code {
            None => Ok(default),
            Some(code) => TextEncoding::MacRoman
                .encode(code)?
                .try_into()
                .map_err(|_| Error::Invalid("type or creator without 4 characters")),
        };
        MacBinary {
            name: name.clone(),
            file_type: at(SETTINGS_FILE, code(&settings.file_type, *b"sce2"))?,
            creator: at(SETTINGS_FILE, code(&settings.creator, *b"26.\xB0"))?,
            finder_flags: 0,
            created: 0,
            modified: 0,
            data_fork,
            resource_fork,
        }
        .to_bytes()
    };

    let data = if let Some(data) = files.get(DATA_FILE) {
        if resources.is_empty() && settings.resources == Some(Placement::Wad) {
            data.clone()
        } else {
            container(data.clone(), write_fork(&resources)?)?
        }
    } else {
        let fork = match settings.resources {
            Some(Placement::Wad) => None,
            _ => match write_fork(&resources) {
                Ok(fork) => Some(fork),
                Err(Error::TooLarge(_)) => {
                    warnings.add(RESOURCES_FOLDER, WarningKind::StoredInWad);
                    None
                }
                Err(error) => return Err(error),
            },
        };
        match fork {
            Some(fork) if levels.is_empty() => container(Vec::new(), fork)?,
            Some(fork) => container(write_wad(levels, &name)?, fork)?,
            None => {
                add_resources(&mut levels, resources)?;
                write_wad(levels, &name)?
            }
        }
    };
    Ok(Merged {
        data,
        warnings: warnings.0,
    })
}

/// Files with their full paths and names.
type NamedFiles<'a> = Vec<(&'a str, &'a str, &'a [u8])>;

/// Files of a scenario folder, sorted by their use.
#[derive(Default)]
struct Folder<'a> {
    /// Path and files of each level folder.
    levels: BTreeMap<i16, (&'a str, NamedFiles<'a>)>,
    /// Files of each folder in `Resources`.
    resources: BTreeMap<&'a str, NamedFiles<'a>>,
}

impl<'a> Folder<'a> {
    fn sort(files: &'a Files, warnings: &mut Warnings) -> Result<Self> {
        let mut sorted = Self::default();
        for (path, data) in files {
            let parts: Vec<_> = path.split('/').collect();
            if parts.iter().any(|part| part.starts_with('.')) {
                continue;
            }
            match parts[..] {
                [DATA_FILE | LEVEL_NAMES_FILE | SETTINGS_FILE] => {}
                [RESOURCES_FOLDER, folder, name] => {
                    let folder = sorted.resources.entry(folder).or_default();
                    folder.push((path, name, data));
                }
                [folder, name] if folder != RESOURCES_FOLDER => {
                    let index = leading_number(folder)
                        .filter(|(_, rest)| rest.is_empty() || rest.starts_with(' '));
                    let Some((index, _)) = index else {
                        warnings.add(path, WarningKind::Ignored);
                        continue;
                    };
                    let level = sorted.levels.entry(index).or_insert((folder, Vec::new()));
                    if level.0 != folder {
                        return at(folder, Err(Error::Invalid("two levels with this number")));
                    }
                    level.1.push((path, name, data));
                }
                _ => warnings.add(path, WarningKind::Ignored),
            }
        }
        Ok(sorted)
    }
}

/// Reads the files of a level.
fn at_level(
    folder: &str,
    files: &NamedFiles,
    index: i16,
    encoding: TextEncoding,
    warnings: &mut Warnings,
) -> Result<Level> {
    let mut maps = Vec::new();
    let mut physics = Vec::new();
    let mut patches = [Vec::new(), Vec::new()];
    let mut terminals = Vec::new();
    let mut scripts = [Vec::new(), Vec::new()];
    for &(path, name, data) in files {
        let file = (path, data);
        let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
        match extension {
            "sceA" => maps.push(file),
            "phyA" => physics.push(file),
            "ShPa" => patches[0].push(file),
            "SnPa" => patches[1].push(file),
            "txt" => terminals.push(file),
            "lua" => scripts[0].push((stem.to_owned(), data.to_vec())),
            "mml" => scripts[1].push((stem.to_owned(), data.to_vec())),
            _ => warnings.add(path, WarningKind::Ignored),
        }
    }

    let (path, data) = only(folder, &maps)?.ok_or_else(|| Error::File {
        path: folder.to_owned(),
        source: Box::new(Error::Invalid("level folder without a .sceA file")),
    })?;
    let mut level = at(path, read_single_level(data))?;
    let map_info = level
        .chunk(Tag::MAP_INFO)
        .ok_or(Error::Invalid("level without a Minf chunk"));
    level.directory_data = at(
        path,
        map_info.and_then(|map_info| directory_data(map_info, name_in_map_info(map_info)?)),
    )?;
    level.index = index;

    if let Some((path, data)) = only(folder, &physics)? {
        let model = at(path, read_single_level(data))?;
        for tag in PHYSICS {
            let chunk = model
                .chunk(tag)
                .ok_or(Error::Invalid("incomplete physics model"));
            set_chunk(&mut level, tag, at(path, chunk)?.to_vec());
        }
    }
    for ((tag, _), files) in PATCHES.into_iter().zip(&patches) {
        if let Some((path, data)) = only(folder, files)? {
            if data.len() > MAX_PATCH_SIZE {
                return at(path, Err(Error::TooLarge("patch of more than 4 MiB")));
            }
            set_chunk(&mut level, tag, data.to_vec());
        }
    }
    let original = level.chunk(Tag::TERMINAL);
    if let Some((path, data)) = only(folder, &terminals)? {
        let chunk = read_text(data).and_then(|text| match original {
            Some(original) => terminal::update(original, &text, encoding),
            None => terminal::from_text(&text, encoding),
        });
        set_chunk(&mut level, Tag::TERMINAL, at(path, chunk)?);
    } else if original.is_some() {
        warnings.add(folder, WarningKind::MissingFile(".term.txt"));
    }
    for ((tag, extension), mut files) in SCRIPTS.into_iter().zip(scripts) {
        let original = level.chunk(tag);
        if files.is_empty() {
            if original.is_some_and(|chunk| read_scripts(chunk).is_ok_and(|all| !all.is_empty())) {
                warnings.add(folder, WarningKind::MissingFile(extension));
            }
            continue;
        }
        files.sort_by_cached_key(|(name, _)| name.to_lowercase());
        // The original keeps the order of the scripts and their exact names.
        let unchanged = original.is_some_and(|chunk| {
            read_scripts(chunk)
                .and_then(|scripts| script_files(scripts, encoding))
                .is_ok_and(|original| original == files)
        });
        if !unchanged {
            let scripts = files.into_iter().map(|(name, data)| {
                let path = format!("{folder}/{name}.{extension}");
                let name = at(
                    &path,
                    encoding.encode(&name).and_then(|name| {
                        name_field(&name)?;
                        Ok(name)
                    }),
                )?;
                Ok(Script { name, data })
            });
            let scripts: Vec<_> = scripts.collect::<Result<_>>()?;
            set_chunk(&mut level, tag, at(folder, write_scripts(&scripts))?);
        }
    }
    Ok(level)
}

/// Returns the only file of a type, if there is one.
fn only<'a>(folder: &str, files: &[(&'a str, &'a [u8])]) -> Result<Option<(&'a str, &'a [u8])>> {
    match files {
        [] => Ok(None),
        [file] => Ok(Some(*file)),
        _ => at(
            folder,
            Err(Error::Invalid("several files of the same type")),
        ),
    }
}

/// Reads the first level of a WAD file.
fn read_single_level(file: &[u8]) -> Result<Level> {
    let container = MacBinary::parse(file)?;
    let data = container
        .as_ref()
        .map_or(file, |container| &container.data_fork);
    WadFile::parse(data)?
        .levels
        .into_iter()
        .next()
        .ok_or(Error::Invalid("file without a level"))
}

/// Sets the names in the level selection.
fn rename_levels(
    levels: &mut BTreeMap<i16, Level>,
    list: &[u8],
    encoding: TextEncoding,
) -> Result<()> {
    for (index, name) in parse_list(&read_text(list)?, encoding)? {
        if let Some(level) = levels.get_mut(&index) {
            level.directory_data.truncate(8);
            level.directory_data.extend(name_field(&name)?);
        }
    }
    Ok(())
}

/// Resource whose type may depend on where it is stored.
struct AnyResource {
    kind: Kind,
    id: i16,
    name: Option<Vec<u8>>,
    data: Vec<u8>,
    /// A color table from a file, in the layout of the Windows 95 version. A
    /// resource fork needs the layout of Mac OS.
    is_new_table: bool,
}

impl AnyResource {
    fn kind(&self, placement: Placement) -> Tag {
        match self.kind {
            Kind::Fixed(tag) => tag,
            Kind::Text => text_type(placement),
        }
    }
}

fn read_resources(
    folders: &BTreeMap<&str, NamedFiles>,
    settings: &Settings,
    options: MergeOptions,
    encoding: TextEncoding,
    warnings: &mut Warnings,
) -> Result<Vec<AnyResource>> {
    let mut resources: Vec<AnyResource> = Vec::new();
    let mut palettes = BTreeMap::new();
    let cinemascope = &settings.cinemascope;
    let mut unused = cinemascope.clone();
    for (&folder, files) in folders {
        let mut names = Names::new();
        for &(path, name, data) in files {
            if name == NAMES_FILE {
                names = at(
                    path,
                    read_text(data).and_then(|text| parse_list(&text, encoding)),
                )?;
            }
        }
        for &(path, name, data) in files {
            if name == NAMES_FILE {
                continue;
            }
            let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
            let (Some(kind), Some((id, _))) = (kind_of_folder(folder), leading_number(name)) else {
                warnings.add(path, WarningKind::Ignored);
                continue;
            };
            let is_picture = matches!(kind, Kind::Fixed(PICTURE));
            let data = if is_picture && is_picture_file(extension) {
                unused.retain(|&other| other != id);
                let picture = at(
                    path,
                    picture::from_file(
                        data,
                        cinemascope.contains(&id),
                        options.pictures,
                        settings.pictures.unwrap_or_default(),
                    ),
                )?;
                if let Some(palette) = picture.new_palette {
                    palettes.insert(id, palette);
                }
                picture.data
            } else {
                at(path, from_file(folder, extension, &kind, data, encoding))?
            };
            let is_new_table = folder == "CLUT";
            resources.push(AnyResource {
                kind,
                id,
                name: names.get(&id).cloned(),
                data,
                is_new_table,
            });
        }
    }
    if !unused.is_empty() {
        let error = Error::Invalid("cinemascope lists a number without a picture file");
        return at(SETTINGS_FILE, Err(error));
    }
    // The color table of an edited picture must have the same colors.
    for resource in &mut resources {
        if let Kind::Fixed(COLOR_TABLE) = resource.kind
            && let Some(palette) = palettes.get(&resource.id)
        {
            resource.data = clut::with_palette(&resource.data, palette);
        }
    }
    Ok(resources)
}

/// Returns whether [`picture::from_file`] converts files with an extension.
fn is_picture_file(extension: &str) -> bool {
    ["png", "bmp", "jpg", "jpeg"]
        .iter()
        .any(|known| extension.eq_ignore_ascii_case(known))
}

/// Checks that no two resources have the same type and ID.
fn check_unique(resources: &[AnyResource], placement: Placement) -> Result<()> {
    let mut keys: Vec<_> = resources
        .iter()
        .map(|resource| (resource.kind(placement), resource.id))
        .collect();
    keys.sort();
    match keys.windows(2).find(|pair| pair[0] == pair[1]) {
        None => Ok(()),
        Some(pair) => {
            let (Tag(kind), id) = pair[0];
            let path = format!("{RESOURCES_FOLDER}: {} {id}", kind.escape_ascii());
            at(&path, Err(Error::Invalid("two files for this resource")))
        }
    }
}

fn write_fork(resources: &[AnyResource]) -> Result<Vec<u8>> {
    check_unique(resources, Placement::Fork)?;
    if resources.is_empty() {
        return Ok(Vec::new());
    }
    let mut resources: Vec<_> = resources
        .iter()
        .map(|resource| {
            Ok(Resource {
                kind: resource.kind(Placement::Fork),
                id: resource.id,
                name: resource.name.clone(),
                attributes: 0,
                data: if resource.is_new_table {
                    clut::to_mac(&resource.data)?
                } else {
                    resource.data.clone()
                },
            })
        })
        .collect::<Result<_>>()?;
    resources.sort_by_key(|resource| (resource.kind, resource.id));
    ResourceFork {
        attributes: 0,
        resources,
    }
    .to_bytes()
}

/// Adds the resources to the directory, one entry for each ID.
fn add_resources(levels: &mut BTreeMap<i16, Level>, resources: Vec<AnyResource>) -> Result<()> {
    check_unique(&resources, Placement::Wad)?;
    let mut entries: BTreeMap<i16, Level> = BTreeMap::new();
    for resource in resources {
        let tag = resource.kind(Placement::Wad);
        let entry = entries.entry(resource.id).or_insert_with(|| Level {
            index: resource.id,
            directory_data: Vec::new(),
            chunks: Vec::new(),
        });
        if entry.directory_data.is_empty()
            && let Some(name) = &resource.name
        {
            let field = at(RESOURCES_FOLDER, name_field(name))?;
            entry.directory_data = [&[0; 8][..], &field].concat();
        }
        entry.chunks.push(Chunk::new(tag, resource.data));
    }
    for (id, mut entry) in entries {
        if levels.contains_key(&id) {
            let path = format!("{RESOURCES_FOLDER}: {id}");
            return at(
                &path,
                Err(Error::Invalid(
                    "a resource in the WAD cannot have the number of a level",
                )),
            );
        }
        if entry.directory_data.is_empty() {
            entry.directory_data = vec![0; 8 + super::level::NAME_SIZE];
        }
        entry.chunks.sort_by_key(|chunk| rank(chunk.tag));
        levels.insert(id, entry);
    }
    Ok(())
}

fn write_wad(levels: BTreeMap<i16, Level>, name: &[u8]) -> Result<Vec<u8>> {
    let mut wad = WadFile {
        levels: levels.into_values().collect(),
        ..WadFile::default()
    };
    let field = wad
        .file_name
        .get_mut(..name.len())
        .filter(|field| field.len() < 64)
        .ok_or(Error::TooLarge("name of the scenario"))?;
    field.copy_from_slice(name);
    wad.to_bytes()
}
