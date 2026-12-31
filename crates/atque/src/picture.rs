//! Pictures and color tables: conversion of `PICT` and `clut` resources.
//!
//! The formats are described in `app/docs/content/en/design/resources.md`.

mod bmp;
pub(crate) mod clut;
mod jpeg;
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

/// PNG or JPEG file for a `PICT` resource.
pub(crate) struct PictureFile {
    pub extension: &'static str,
    pub data: Vec<u8>,
    /// The picture was made with Cinemascope. A PNG cannot express this, so
    /// [`from_file`] needs it.
    pub cinemascope: bool,
    /// How the resource holds the picture.
    pub mode: PictureMode,
}

/// `PICT` resource for a picture file.
pub(crate) struct PictResource {
    pub data: Vec<u8>,
    /// Palette of an edited indexed picture. `None` if the picture looks like
    /// the original, or if it has no palette.
    pub new_palette: Option<Vec<Color>>,
}

/// Converts a `PICT` resource to a file.
///
/// # Returns
///
/// The JPEG file in the resource, or a PNG file that also keeps the resource.
///
/// # Errors
///
/// Fails if the picture is damaged, or is not a single bitmap.
pub(crate) fn to_file(resource: &[u8]) -> Result<PictureFile> {
    if let Some(file) = pict::jpeg_file(resource) {
        return Ok(PictureFile {
            extension: "jpg",
            data: file.to_vec(),
            cinemascope: false,
            mode: PictureMode::Legacy,
        });
    }
    let (picture, embedded) = pict::read(resource)?;
    Ok(PictureFile {
        extension: "png",
        data: match embedded {
            Some(file) => png::with_original(file, resource)?,
            None => png::write(&picture, Some(resource))?,
        },
        cinemascope: picture.cinemascope,
        mode: mode_of(embedded),
    })
}

/// File format of a [`PictureImage`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    /// PNG.
    Png,
    /// JPEG.
    Jpeg,
}

/// A picture as an image file, to show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureImage {
    /// Content of the image file.
    pub data: Vec<u8>,
    /// Format of the file.
    pub format: ImageFormat,
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
    /// The picture has twice the width of its frame, so that Aleph One draws it
    /// over the whole width of the terminal.
    pub cinemascope: bool,
}

/// Converts a `PICT` resource to an image to show.
///
/// Unlike [`to_file`], the image does not contain the resource.
///
/// # Errors
///
/// Fails if the picture is damaged, or is not a single bitmap.
pub(crate) fn to_image(resource: &[u8]) -> Result<PictureImage> {
    if let Some(file) = pict::jpeg_file(resource) {
        let (width, height) = jpeg::size(file).ok_or(Error::Invalid("not a valid JPEG file"))?;
        return Ok(PictureImage {
            data: file.to_vec(),
            format: ImageFormat::Jpeg,
            width,
            height,
            cinemascope: false,
        });
    }
    let (picture, embedded) = pict::read(resource)?;
    Ok(PictureImage {
        data: match embedded {
            Some(file) => file.to_vec(),
            None => png::write(&picture, None)?,
        },
        format: ImageFormat::Png,
        width: picture.width,
        height: picture.height,
        cinemascope: picture.cinemascope,
    })
}

fn mode_of(embedded: Option<&[u8]>) -> PictureMode {
    match embedded {
        Some(_) => PictureMode::Embed,
        None => PictureMode::Legacy,
    }
}

/// Converts a PNG, BMP or JPEG file to a `PICT` resource.
///
/// # Arguments
///
/// * `file` - The file. If it is a PNG file with the resource that it was made
///   from, and still looks the same, that resource is used.
/// * `cinemascope` - Whether the picture has twice the width of its frame. Such
///   a picture is never embedded, because Aleph One would cut its right half.
/// * `mode` - How the resource holds the picture. `None` keeps the way of an
///   unchanged picture, and uses `default` for others. JPEG files are always
///   stored as they are.
///
/// # Errors
///
/// Fails if the file is damaged, has transparent pixels or is too large.
pub(crate) fn from_file(
    file: &[u8],
    cinemascope: bool,
    mode: Option<PictureMode>,
    default: PictureMode,
) -> Result<PictResource> {
    if jpeg::is_jpeg(file) {
        if cinemascope {
            return Err(Error::Invalid(
                "a Cinemascope picture cannot be a JPEG file",
            ));
        }
        let (width, height) = jpeg::size(file).ok_or(Error::Invalid("not a valid JPEG file"))?;
        return Ok(PictResource {
            data: pict::write_embedded(file, width, height)?,
            new_palette: None,
        });
    }
    let is_bmp = bmp::is_bmp(file);
    let (mut picture, original) = if is_bmp {
        (bmp::read(file)?, None)
    } else {
        png::read(file)?
    };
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
            let file = if is_bmp {
                png::write(&picture, None)?
            } else {
                png::without_original(file)
            };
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

/// Makes a picture cover the whole terminal, if it is as wide as that.
///
/// Aleph One only does this if the frame in the resource is narrower than the
/// pixels. Many tools write a frame of the same size, and the game then shrinks
/// the picture to half of the terminal.
///
/// # Arguments
///
/// * `resource` - A `PICT` resource that a terminal shows next to text. Only the
///   width of its frame changes, unless it has an embedded PNG file: Aleph One
///   would cut that, so it becomes a bitmap.
///
/// # Returns
///
/// Whether the resource changed.
pub(crate) fn fill_terminal(resource: &mut Vec<u8>) -> bool {
    // Avoids unpacking all other pictures.
    if pict::frame_width(resource) != Some(DOUBLE_WIDTH) {
        return false;
    }
    let new = match pict::read(resource) {
        Ok((picture, _)) if picture.width != DOUBLE_WIDTH => return false,
        Ok((_, None)) => None,
        Ok((mut picture, Some(_))) => {
            picture.cinemascope = true;
            match pict::write(&picture) {
                Ok(new) => Some(new),
                Err(_) => return false,
            }
        }
        // JPEG files, and pictures with drawing commands.
        Err(_) => return false,
    };
    match new {
        Some(new) => *resource = new,
        None => pict::set_frame_width(resource, FRAME_WIDTH),
    }
    true
}

#[cfg(test)]
mod tests;
