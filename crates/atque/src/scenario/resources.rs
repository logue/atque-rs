//! Converts resources to files and back.
//!
//! | Folder     | File   | Content                                        |
//! | ---------- | ------ | ---------------------------------------------- |
//! | `PICT`     | `.png` | Picture                                        |
//! | `PICT`     | `.pct` | Other pictures, after 512 zero bytes           |
//! | `TEXT`     | `.txt` | Text, `text` in a WAD                          |
//! | `term`     | `.txt` | Marathon 1 terminal                            |
//! | hexadecimal| `.txt` | `STR#` as a list, others as text               |
//! | hexadecimal| `.bin` | Unchanged data of any type                     |

use super::settings::Placement;
use super::{PictureMode, to_editable};
use crate::encoding::TextEncoding;
use crate::{Error, Result, Tag, picture, str_list};

pub(super) const PICTURE: Tag = Tag(*b"PICT");
pub(super) const COLOR_TABLE: Tag = Tag(*b"clut");
pub(super) const TEXT: Tag = Tag(*b"TEXT");
/// Text in the WAD of the Windows 95 version.
pub(super) const WAD_TEXT: Tag = Tag(*b"text");
const STRING_LIST: Tag = Tag(*b"STR#");

/// Size of the empty header of a `.pct` file.
const PICTURE_HEADER_SIZE: usize = 512;

/// File for a resource.
pub(super) struct ResourceFile {
    /// Folder in `Resources`.
    pub folder: String,
    pub extension: &'static str,
    pub data: Vec<u8>,
    /// Why text or a picture was not converted.
    pub error: Option<Error>,
    /// The picture has twice the width of its frame.
    pub cinemascope: bool,
    /// How the resource holds the picture.
    pub picture_mode: PictureMode,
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
    if kind == PICTURE {
        let folder = "PICT".to_owned();
        return match picture::to_png(data) {
            Ok(file) => ResourceFile {
                folder,
                extension: "png",
                data: file.data,
                error: None,
                cinemascope: file.cinemascope,
                picture_mode: file.mode,
            },
            Err(error) => ResourceFile {
                folder,
                extension: "pct",
                data: [&[0; PICTURE_HEADER_SIZE], data].concat(),
                error: Some(error),
                cinemascope: false,
                picture_mode: PictureMode::Legacy,
            },
        };
    }
    let (folder, text) = if kind == Tag::TERMINAL {
        let text = to_editable(data, encoding).and_then(|text| {
            if text.contains('\n') {
                return Err(Error::Invalid("line feed in a terminal of Marathon"));
            }
            Ok(text.replace('\r', "\n"))
        });
        ("term".to_owned(), text)
    } else if kind == text_type(placement) {
        ("TEXT".to_owned(), to_editable(data, encoding))
    } else if kind == TEXT || kind == WAD_TEXT {
        (hexadecimal.clone(), to_editable(data, encoding))
    } else if kind == STRING_LIST {
        let text = str_list::to_text(data, encoding).and_then(|text| {
            if str_list::from_text(&text, encoding)? != data {
                return Err(Error::Invalid("text that does not survive a conversion"));
            }
            Ok(text)
        });
        (hexadecimal.clone(), text)
    } else {
        return ResourceFile {
            folder: hexadecimal,
            extension: "bin",
            data: data.to_vec(),
            error: None,
            cinemascope: false,
            picture_mode: PictureMode::Legacy,
        };
    };
    match text {
        Ok(text) => ResourceFile {
            folder,
            extension: "txt",
            data: text.into_bytes(),
            error: None,
            cinemascope: false,
            picture_mode: PictureMode::Legacy,
        },
        Err(error) => ResourceFile {
            folder: hexadecimal,
            extension: "bin",
            data: data.to_vec(),
            error: Some(error),
            cinemascope: false,
            picture_mode: PictureMode::Legacy,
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
        "snd" => Kind::Fixed(Tag(*b"snd ")),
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
/// supported yet.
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
        ("PICT" | "CLUT" | "snd", _, _) => Err(Error::Unsupported("files of this type")),
        (_, Kind::Fixed(STRING_LIST), "txt") => str_list::from_text(&text()?, encoding),
        (_, Kind::Fixed(TEXT | WAD_TEXT), "txt") => encoding.encode(&text()?),
        _ => Ok(data.to_vec()),
    }
}
