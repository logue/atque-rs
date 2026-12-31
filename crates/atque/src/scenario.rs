//! Splits a scenario into editable files and merges them again.
//!
//! Files are kept in memory, with paths relative to the scenario folder, so
//! that this also works without a file system. The folder has the layout of the
//! original Atque; see `app/docs/content/en/design/folder-layout.md`.

mod level;
mod merge;
mod names;
mod resources;
pub(crate) mod settings;
mod split;

use std::collections::BTreeMap;
use std::fmt;

pub use merge::merge;
pub use split::split;

use crate::encoding::TextEncoding;
use crate::{Error, Result};

/// Files of a scenario folder. The key is the path with `/` between its parts.
pub type Files = BTreeMap<String, Vec<u8>>;

/// Data fork of a file that is not a scenario.
const DATA_FILE: &str = "Data.bin";
/// Names in the level selection that differ from the level names.
const LEVEL_NAMES_FILE: &str = "Level Select Names.txt";
/// Folder of the resources.
const RESOURCES_FOLDER: &str = "Resources";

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
    /// Encoding for the text in the scenario. `None` uses the one in
    /// `atque.toml`, or Shift_JIS without that file.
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
    /// Merge: the resources are too large for a resource fork, so they are
    /// stored in the WAD.
    StoredInWad,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: ", self.path)?;
        match &self.kind {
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
