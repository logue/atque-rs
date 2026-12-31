//! Pictures: conversion between `PICT` resources and PNG.
//!
//! The formats are described in `app/docs/content/en/design/resources.md`.

mod pict;
mod png;

use crate::scenario::PictureMode;
use crate::{Error, Result};

/// Width of the pictures that Cinemascope fits into half of the terminal.
const DOUBLE_WIDTH: usize = 614;
/// Width of the frame that Cinemascope writes, which is what the games expect.
const FRAME_WIDTH: usize = 307;

/// Color as red, green and blue.
pub(crate) type Color = [u8; 3];

/// Pixels of a picture, row by row from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pixels {
    /// One index into the palette of up to 256 colors for each pixel.
    Indexed {
        palette: Vec<Color>,
        indices: Vec<u8>,
    },
    /// One color for each pixel.
    Direct(Vec<Color>),
}

/// A bitmap picture.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Picture {
    width: usize,
    height: usize,
    pixels: Pixels,
    /// The frame has half of the width, so that the picture fills the terminal.
    cinemascope: bool,
}

impl Picture {
    /// Returns whether the pictures look the same.
    fn looks_like(&self, other: &Self) -> bool {
        (self.width, self.height) == (other.width, other.height) && self.colors().eq(other.colors())
    }

    /// Returns the color of each pixel.
    fn colors(&self) -> Box<dyn Iterator<Item = Color> + '_> {
        match &self.pixels {
            Pixels::Indexed { palette, indices } => {
                Box::new(indices.iter().map(|&index| palette[usize::from(index)]))
            }
            Pixels::Direct(colors) => Box::new(colors.iter().copied()),
        }
    }
}

/// PNG file for a `PICT` resource.
pub(crate) struct PngFile {
    pub data: Vec<u8>,
    /// The picture was made with Cinemascope. A PNG cannot express this, so
    /// [`from_png`] needs it.
    pub cinemascope: bool,
    /// How the resource holds the picture.
    pub mode: PictureMode,
}

/// `PICT` resource for a PNG file.
pub(crate) struct PictResource {
    pub data: Vec<u8>,
    /// Palette of an edited indexed picture. `None` if the picture looks like
    /// the original, or if it has no palette.
    pub new_palette: Option<Vec<Color>>,
}

/// Converts a `PICT` resource to a PNG file, which also keeps the resource.
///
/// # Errors
///
/// Fails if the picture is damaged, or is not a single bitmap.
pub(crate) fn to_png(resource: &[u8]) -> Result<PngFile> {
    let (picture, embedded) = pict::read(resource)?;
    Ok(PngFile {
        data: match embedded {
            Some(file) => png::with_original(file, resource)?,
            None => png::write(&picture, resource)?,
        },
        cinemascope: picture.cinemascope,
        mode: mode_of(embedded),
    })
}

fn mode_of(embedded: Option<&[u8]>) -> PictureMode {
    match embedded {
        Some(_) => PictureMode::Embed,
        None => PictureMode::Legacy,
    }
}

/// Converts a PNG file to a `PICT` resource.
///
/// # Arguments
///
/// * `file` - The PNG file. The resource that it was made from is used if it
///   still looks the same.
/// * `cinemascope` - Whether the picture has twice the width of its frame. Such
///   a picture is never embedded, because Aleph One would cut its right half.
/// * `mode` - How the resource holds the picture. `None` keeps the way of an
///   unchanged picture, and uses `default` for others.
///
/// # Errors
///
/// Fails if the file is damaged, has transparent pixels or is too large.
pub(crate) fn from_png(
    file: &[u8],
    cinemascope: bool,
    mode: Option<PictureMode>,
    default: PictureMode,
) -> Result<PictResource> {
    let (mut picture, original) = png::read(file)?;
    if cinemascope && picture.width != DOUBLE_WIDTH {
        return Err(Error::Invalid(
            "a Cinemascope picture must be 614 pixels wide",
        ));
    }
    picture.cinemascope = cinemascope;
    let mode = mode.map(|mode| {
        if cinemascope {
            PictureMode::Legacy
        } else {
            mode
        }
    });
    let mut unchanged = false;
    if let Some(resource) = original
        && let Ok((original, embedded)) = pict::read(&resource)
        && original.looks_like(&picture)
    {
        unchanged = true;
        let same_mode = mode.is_none_or(|mode| mode == mode_of(embedded));
        if same_mode && original.cinemascope == cinemascope {
            return Ok(PictResource {
                data: resource,
                new_palette: None,
            });
        }
    }
    let data = match mode.unwrap_or(default) {
        PictureMode::Embed if !cinemascope => {
            let file = png::without_original(file);
            pict::write_embedded(&file, picture.width, picture.height)?
        }
        _ => pict::write(&picture)?,
    };
    Ok(PictResource {
        data,
        new_palette: match picture.pixels {
            Pixels::Indexed { palette, .. } if !unchanged => Some(palette),
            _ => None,
        },
    })
}

/// Size of a `clut` in the layout of the Windows 95 version.
const WINDOWS_CLUT_SIZE: usize = 6 + 256 * 6;

/// Writes a `clut` with a palette, in the same layout as the old one.
pub(crate) fn write_clut(old: &[u8], palette: &[Color]) -> Vec<u8> {
    let wide = |color: &Color| color.map(|value| [value; 2]).concat();
    if old.len() == WINDOWS_CLUT_SIZE {
        let mut clut = vec![1, 0, 0, 0, 0, 0];
        clut.extend(palette.iter().flat_map(wide));
        clut.resize(WINDOWS_CLUT_SIZE, 0);
        clut
    } else {
        [&[0; 4][..], &pict::color_table(palette)].concat()
    }
}

#[cfg(test)]
mod tests;
