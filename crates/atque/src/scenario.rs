//! Splits a scenario into editable files and merges them again.
//!
//! Files are kept in memory, with paths relative to the scenario folder, so
//! that this also works without a file system. The folder has the layout of the
//! original Atque; see `app/docs/content/en/design/folder-layout.md`.
//!
//! [`ScenarioFile`] edits terminals in the scenario file itself instead.

mod editor;
mod level;
mod merge;
mod names;
mod resources;
pub(crate) mod settings;
mod split;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub use editor::{LevelInfo, ScenarioFile};
pub use merge::merge;
pub use split::split;

pub use crate::picture::{ImageFormat, PictureImage};

use crate::encoding::TextEncoding;
use crate::{Error, Result, picture, terminal, wad};

/// Files of a scenario folder. The key is the path with `/` between its parts.
pub type Files = BTreeMap<String, Vec<u8>>;

/// Data fork of a file that is not a scenario.
const DATA_FILE: &str = "Data.bin";
/// Names in the level selection that differ from the level names.
const LEVEL_NAMES_FILE: &str = "Level Select Names.txt";
/// Folder of the resources.
const RESOURCES_FOLDER: &str = "Resources";

/// Number of the text resource with the MML for the whole scenario.
const MML_ID: i16 = 128;

/// Chooses the encoding of a scenario.
///
/// # Arguments
///
/// * `option` - The encoding that the user asks for, which always wins.
/// * `mml` - The MML for the whole scenario, which may have a comment with the
///   encoding.
///
/// # Returns
///
/// The encoding if it is known, and what to tell the user.
fn choose_encoding(
    option: Option<TextEncoding>,
    mml: Option<&[u8]>,
) -> (Option<TextEncoding>, Option<WarningKind>) {
    match (option, mml.and_then(TextEncoding::declared)) {
        (_, Some(Err(name))) => (option, Some(WarningKind::UnknownEncoding(name))),
        (Some(used), Some(Ok(declared))) if used != declared => {
            (Some(used), Some(WarningKind::OtherEncoding(declared, used)))
        }
        (_, declared) => (option.or(declared.and_then(std::result::Result::ok)), None),
    }
}

/// What Aleph One adds to the number of a picture to find a version with more
/// colors, in the order of its search.
const PICTURE_OFFSETS: [i16; 3] = [20000, 10000, 0];

/// Returns the numbers of all pictures that terminals show next to text.
///
/// # Arguments
///
/// * `chunks` - The `term` chunks of the levels.
fn pictures_beside_text<'a>(chunks: impl IntoIterator<Item = &'a [u8]>) -> BTreeSet<i16> {
    chunks
        .into_iter()
        .flat_map(terminal::pictures_beside_text)
        .flat_map(|id| PICTURE_OFFSETS.map(|offset| id.checked_add(offset)))
        .flatten()
        .collect()
}

/// Makes wide pictures in the WAD cover the whole terminal.
///
/// # Arguments
///
/// * `levels` - Entries of the WAD.
/// * `ids` - Pictures that terminals show next to text.
///
/// # Returns
///
/// Whether a picture changed.
fn fill_terminals<'a>(
    levels: impl IntoIterator<Item = &'a mut wad::Level>,
    ids: &BTreeSet<i16>,
) -> bool {
    let mut has_changed = false;
    for level in levels {
        if ids.contains(&level.index) {
            for chunk in &mut level.chunks {
                has_changed |=
                    chunk.tag == resources::PICTURE && picture::fill_terminal(&mut chunk.data);
            }
        }
    }
    has_changed
}

/// Finds the MML for the whole scenario in a scenario folder.
///
/// # Returns
///
/// The path and content of the file.
fn find_mml(files: &Files) -> Option<(&String, &Vec<u8>)> {
    let folder = format!("{RESOURCES_FOLDER}/TEXT/");
    files.iter().find(|(path, _)| {
        path.strip_prefix(&folder)
            .and_then(names::leading_number)
            .is_some_and(|(id, _)| id == MML_ID)
    })
}

/// Returns the encoding for the text of a scenario folder.
///
/// # Arguments
///
/// * `files` - Files of the folder.
/// * `settings` - Content of its `atque.toml`.
/// * `option` - The encoding that the user asks for.
///
/// # Returns
///
/// The encoding of the option, the comment in the MML, the settings, or
/// Shift_JIS; and a warning with its path.
pub(crate) fn folder_encoding(
    files: &Files,
    settings: &settings::Settings,
    option: Option<TextEncoding>,
) -> (TextEncoding, Option<Warning>) {
    let mml = find_mml(files);
    let (encoding, kind) = choose_encoding(option, mml.map(|(_, data)| data.as_slice()));
    let warning = kind.zip(mml).map(|(kind, (path, _))| Warning {
        path: path.clone(),
        kind,
    });
    let encoding = encoding
        .or(settings.encoding)
        .unwrap_or(TextEncoding::ShiftJis);
    (encoding, warning)
}

/// How a merge stores the pictures of `.png` files.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PictureMode {
    /// As bitmaps, which every version of the game can read.
    #[default]
    Legacy,
    /// As the PNG files themselves, in a `PICT` that only Aleph One can read.
    Embed,
}

/// Options of [`merge`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MergeOptions {
    /// Encoding for the text in the scenario. `None` uses the one in a comment
    /// like `<!-- Encode: Shift_JIS -->` in the text resource 128, the one in
    /// `atque.toml`, or Shift_JIS, in this order.
    pub encoding: Option<TextEncoding>,
    /// How to store pictures. `None` keeps unchanged pictures as they were, and
    /// uses the mode in `atque.toml` for others, or [`PictureMode::Legacy`]
    /// without it.
    pub pictures: Option<PictureMode>,
}

/// Result of [`split`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Split {
    /// Files to write to the scenario folder.
    pub files: Files,
    /// Things that the user should know about the files.
    pub warnings: Vec<Warning>,
}

/// Result of [`merge`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    /// The scenario file.
    pub data: Vec<u8>,
    /// Things that the user should know about the scenario.
    pub warnings: Vec<Warning>,
}

/// A note about a file that does not keep a split or merge from working.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    /// Path in the scenario folder.
    pub path: String,
    /// What the user should know.
    pub kind: WarningKind,
}

impl Warning {
    /// Returns the level and the file that the warning is about.
    #[must_use]
    pub fn place(&self) -> Place<'_> {
        let (folder, file) = match self.path.split_once('/') {
            Some((folder, file)) => (folder, Some(file)),
            // Only files are ignored, so that this is none of a level.
            None if self.kind == WarningKind::Ignored => ("", None),
            None => (self.path.as_str(), None),
        };
        match names::leading_number(folder) {
            Some((level, name)) => Place {
                level: Some(level),
                level_name: Some(name.trim_start()).filter(|name| !name.is_empty()),
                file,
            },
            None => Place {
                level: None,
                level_name: None,
                file: Some(&self.path),
            },
        }
    }
}

/// The part of a scenario folder that a [`Warning`] is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place<'a> {
    /// Number of the level, or `None` for a file of the whole scenario.
    pub level: Option<i16>,
    /// Name of the level as in the name of its folder, if it has one.
    pub level_name: Option<&'a str>,
    /// Path of the file in the folder of the level, or in the scenario folder
    /// without a level. `None` for the level as a whole.
    pub file: Option<&'a str>,
}

/// Kinds of [`Warning`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum WarningKind {
    /// Split: the data could not be converted to text and is kept as it is.
    NotConverted(Error),
    /// Split: the text does not describe these terminals completely. They stay
    /// the same as long as their text is not edited.
    IncompleteTerminals(Vec<usize>),
    /// Split: the data fork is not a map for Marathon 2 or later.
    NotAMap,
    /// Split: a value that the folder cannot hold is lost.
    Lost(&'static str),
    /// Merge: the file or folder has no meaning in a scenario folder.
    Ignored,
    /// Merge: the text file is missing, so the data in the `.sceA` file is used.
    MissingFile(&'static str),
    /// The comment in the MML of the scenario names an encoding that is not
    /// supported, so it is ignored.
    UnknownEncoding(String),
    /// The comment in the MML of the scenario names the first encoding, but the
    /// options ask for the second.
    OtherEncoding(TextEncoding, TextEncoding),
    /// Merge: the resources are too large for a resource fork, so they are
    /// stored in the WAD.
    StoredInWad,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.kind)
    }
}

impl fmt::Display for WarningKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WarningKind::NotConverted(error) => write!(f, "kept as it is, because {error}"),
            WarningKind::IncompleteTerminals(numbers) => {
                let numbers: Vec<_> = numbers.iter().map(ToString::to_string).collect();
                let numbers = numbers.join(", ");
                write!(f, "editing these terminals loses something: {numbers}")
            }
            WarningKind::NotAMap => f.write_str("not a map for Marathon 2 or later"),
            WarningKind::Lost(what) => write!(f, "{what} cannot be kept"),
            WarningKind::Ignored => f.write_str("ignored"),
            WarningKind::MissingFile(name) => {
                write!(f, "no {name} file, so the data in the .sceA file is used")
            }
            WarningKind::UnknownEncoding(name) => {
                write!(f, "the encoding {name} in the comment is not supported")
            }
            WarningKind::OtherEncoding(declared, used) => {
                write!(f, "the comment says {declared}, but {used} is used")
            }
            WarningKind::StoredInWad => {
                f.write_str("too large for a resource fork, so stored in the WAD")
            }
        }
    }
}

/// Collects warnings.
#[derive(Default)]
struct Warnings(Vec<Warning>);

impl Warnings {
    fn add(&mut self, path: impl Into<String>, kind: WarningKind) {
        self.0.push(Warning {
            path: path.into(),
            kind,
        });
    }
}

/// Adds the path of the file to an error.
fn at<T>(path: &str, result: Result<T>) -> Result<T> {
    result.map_err(|error| Error::File {
        path: path.to_owned(),
        source: Box::new(error),
    })
}

/// Reads a UTF-8 text file, without a byte order mark.
pub(crate) fn read_text(data: &[u8]) -> Result<String> {
    let text = TextEncoding::Utf8.decode(data)?;
    Ok(match text.strip_prefix('\u{FEFF}') {
        Some(text) => text.to_owned(),
        None => text,
    })
}

/// Decodes text if encoding it again gives the same bytes.
fn to_editable(data: &[u8], encoding: TextEncoding) -> Result<String> {
    let text = encoding.decode(data)?;
    if text.starts_with('\u{FEFF}') || encoding.encode(&text)? != data {
        return Err(Error::Invalid("text that does not survive a conversion"));
    }
    Ok(text)
}

#[cfg(test)]
mod tests;
