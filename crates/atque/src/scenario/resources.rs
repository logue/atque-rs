//! Converts resources to files and back.
//!
//! | Folder     | File   | Content                                        |
//! | ---------- | ------ | ---------------------------------------------- |
//! | `PICT`     | `.png` | Picture                                        |
//! | `PICT`     | `.pct` | Other pictures, after 512 zero bytes           |
//! | `PICT`     | `.jpg` | Picture that is a JPEG file                    |
//! | `CLUT`     | `.act` | Color table                                    |
//! | `snd`      | `.wav` | Sound                                          |
//! | `TEXT`     | `.txt` | Text, `text` in a WAD                          |
//! | `term`     | `.txt` | Marathon 1 terminal                            |
//! | hexadecimal| `.txt` | `STR#` as a list, others as text               |
//! | hexadecimal| `.bin` | Unchanged data of any type                     |

use super::settings::Placement;
use super::{PictureMode, to_editable};
use crate::encoding::TextEncoding;
use crate::picture::{self, clut};
use crate::{Error, Result, Tag, sound, str_list};

pub(super) const PICTURE: Tag = Tag(*b"PICT");
pub(super) const COLOR_TABLE: Tag = Tag(*b"clut");
pub(super) const TEXT: Tag = Tag(*b"TEXT");
/// Text in the WAD of the Windows 95 version.
pub(super) const WAD_TEXT: Tag = Tag(*b"text");
const SOUND: Tag = Tag(*b"snd ");
const STRING_LIST: Tag = Tag(*b"STR#");

/// Size of the empty header of a `.pct` file.
const PICTURE_HEADER_SIZE: usize = 512;

/// File for a resource.
pub(super) struct ResourceFile {
    /// Folder in `Resources`.
    pub folder: String,
    pub extension: &'static str,
    pub data: Vec<u8>,
    /// Why the resource was not converted.
    pub error: Option<Error>,
    /// The picture has twice the width of its frame.
    pub cinemascope: bool,
    /// How the resource holds the picture.
    pub picture_mode: PictureMode,
}

impl ResourceFile {
    fn new(folder: &str, extension: &'static str, data: Vec<u8>) -> Self {
        Self {
            folder: folder.to_owned(),
            extension,
            data,
            error: None,
            cinemascope: false,
            picture_mode: PictureMode::Legacy,
        }
    }
}

/// Returns the name of the type of text for a placement.
pub(super) fn text_type(placement: Placement) -> Tag {
    match placement {
        Placement::Fork => TEXT,
        Placement::Wad => WAD_TEXT,
    }
}

/// Converts a resource to a file.
pub(super) fn to_file(
    kind: Tag,
    data: &[u8],
    placement: Placement,
    encoding: TextEncoding,
) -> ResourceFile {
    let hexadecimal = format!("{:08x}", u32::from_be_bytes(kind.0));
    let converted = if kind == PICTURE {
        return match picture::to_file(data) {
            Ok(file) => ResourceFile {
                cinemascope: file.cinemascope,
                picture_mode: file.mode,
                ..ResourceFile::new("PICT", file.extension, file.data)
            },
            Err(error) => ResourceFile {
                error: Some(error),
                ..ResourceFile::new("PICT", "pct", [&[0; PICTURE_HEADER_SIZE], data].concat())
            },
        };
    } else if kind == COLOR_TABLE {
        clut::to_act(data, placement == Placement::Fork).map(|file| ("CLUT", "act", file))
    } else if kind == SOUND {
        sound::to_wav(data).map(|file| ("snd", "wav", file))
    } else if kind == Tag::TERMINAL {
        let text = to_editable(data, encoding).and_then(|text| {
            if text.contains('\n') {
                return Err(Error::Invalid("line feed in a terminal of Marathon"));
            }
            Ok(text.replace('\r', "\n"))
        });
        text.map(|text| ("term", "txt", text.into_bytes()))
    } else if [TEXT, WAD_TEXT].contains(&kind) {
        let folder = if kind == text_type(placement) {
            "TEXT"
        } else {
            &hexadecimal
        };
        to_editable(data, encoding).map(|text| (folder, "txt", text.into_bytes()))
    } else if kind == STRING_LIST {
        let text = str_list::to_text(data, encoding).and_then(|text| {
            if str_list::from_text(&text, encoding)? != data {
                return Err(Error::Invalid("text that does not survive a conversion"));
            }
            Ok(text)
        });
        text.map(|text| (hexadecimal.as_str(), "txt", text.into_bytes()))
    } else {
        Ok((hexadecimal.as_str(), "bin", data.to_vec()))
    };
    match converted {
        Ok((folder, extension, data)) => ResourceFile::new(folder, extension, data),
        Err(error) => ResourceFile {
            error: Some(error),
            ..ResourceFile::new(&hexadecimal, "bin", data.to_vec())
        },
    }
}

/// Type of the resources in a folder.
pub(super) enum Kind {
    /// The type is the same wherever the resources are stored.
    Fixed(Tag),
    /// The type depends on where the resources are stored.
    Text,
}

/// Returns the type for a folder in `Resources`, or `None` for other folders.
pub(super) fn kind_of_folder(folder: &str) -> Option<Kind> {
    Some(match folder {
        "PICT" => Kind::Fixed(PICTURE),
        "CLUT" => Kind::Fixed(COLOR_TABLE),
        "snd" => Kind::Fixed(SOUND),
        "term" => Kind::Fixed(Tag::TERMINAL),
        "TEXT" => Kind::Text,
        _ if folder.len() == 8 && folder.bytes().all(|byte| byte.is_ascii_hexdigit()) => {
            Kind::Fixed(Tag(u32::from_str_radix(folder, 16).ok()?.to_be_bytes()))
        }
        _ => return None,
    })
}

/// Converts a file to the data of a resource.
///
/// # Errors
///
/// Fails if the text cannot be converted, or for a format that is not
/// supported.
pub(super) fn from_file(
    folder: &str,
    extension: &str,
    kind: &Kind,
    data: &[u8],
    encoding: TextEncoding,
) -> Result<Vec<u8>> {
    let text = || super::read_text(data);
    match (folder, kind, extension.to_ascii_lowercase().as_str()) {
        ("PICT", _, "pct" | "pict") => data
            .get(PICTURE_HEADER_SIZE..)
            .map(<[u8]>::to_vec)
            .ok_or(Error::OutOfBounds("picture")),
        ("TEXT", _, _) => encoding.encode(&text()?),
        ("term", _, _) => encoding.encode(&text()?.replace("\r\n", "\n").replace('\n', "\r")),
        // The layout of the Windows 95 version. A resource fork needs another.
        ("CLUT", _, "act" | "bmp") => clut::from_file(data),
        ("snd", _, "wav") => sound::from_wav(data),
        ("PICT" | "CLUT" | "snd", _, _) => Err(Error::Unsupported("files of this type")),
        (_, Kind::Fixed(STRING_LIST), "txt") => str_list::from_text(&text()?, encoding),
        (_, Kind::Fixed(TEXT | WAD_TEXT), "txt") => encoding.encode(&text()?),
        _ => Ok(data.to_vec()),
    }
}
