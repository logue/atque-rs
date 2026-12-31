//! Reads and writes PNG files.

use std::ops::Range;

use png::chunk::ChunkType;
use png::{BitDepth, ColorType, Decoder, Encoder, Transformations};

use super::{Color, Picture, Pixels};
use crate::{Error, Result};

/// Chunk with the original `PICT` resource.
///
/// The case of the letters says that it is not critical, that it is private,
/// and that editors must drop it when they change the picture.
const ORIGINAL: ChunkType = ChunkType(*b"aqPT");
const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1A\n";
/// Size of the signature and the header chunk, which is always the first.
const HEADER_END: usize = SIGNATURE.len() + 25;
/// Bytes of a chunk besides its data.
const CHUNK_FRAME: usize = 12;

const DAMAGED: Error = Error::Invalid("not a valid PNG file");
const TRANSPARENT: Error = Error::Invalid("a picture cannot have transparent pixels");

/// Writes a PNG file that can also keep the original resource.
pub(super) fn write(picture: &Picture, original: Option<&[u8]>) -> Result<Vec<u8>> {
    const FAILED: Error = Error::TooLarge("size of the picture");
    let size = |length: usize| u32::try_from(length).map_err(|_| FAILED);
    let mut file = Vec::new();
    let mut encoder = Encoder::new(&mut file, size(picture.width)?, size(picture.height)?);
    encoder.set_depth(BitDepth::Eight);
    let pixels = match &picture.pixels {
        Pixels::Indexed { palette, indices } => {
            encoder.set_color(ColorType::Indexed);
            encoder.set_palette(palette.as_flattened());
            indices
        }
        Pixels::Direct(colors) => {
            encoder.set_color(ColorType::Rgb);
            colors.as_flattened()
        }
    };
    let mut writer = encoder.write_header().map_err(|_| FAILED)?;
    if let Some(original) = original {
        writer.write_chunk(ORIGINAL, original).map_err(|_| FAILED)?;
    }
    writer
        .write_image_data(pixels)
        .and_then(|()| writer.finish())
        .map_err(|_| FAILED)?;
    Ok(file)
}

/// Reads a PNG file, and the original resource if the file still has it.
///
/// Indexed and gray pictures become indexed ones, others direct ones.
pub(super) fn read(file: &[u8]) -> Result<(Picture, Option<Vec<u8>>)> {
    let mut decoder = Decoder::new(std::io::Cursor::new(file));
    let color = decoder.read_header_info().map_err(|_| DAMAGED)?.color_type;
    decoder.set_transformations(if color == ColorType::Indexed {
        Transformations::IDENTITY
    } else {
        Transformations::EXPAND | Transformations::STRIP_16
    });
    let mut reader = decoder.read_info().map_err(|_| DAMAGED)?;
    let mut data = vec![0; reader.output_buffer_size().ok_or(DAMAGED)?];
    let frame = reader.next_frame(&mut data).map_err(|_| DAMAGED)?;
    let (width, height) = (frame.width as usize, frame.height as usize);
    let data = &data[..frame.buffer_size()];

    let gray = || (0..=u8::MAX).map(|value| [value; 3]).collect();
    let pixels = match frame.color_type {
        ColorType::Indexed => {
            let info = reader.info();
            let palette = info.palette.as_deref().ok_or(DAMAGED)?;
            let palette: Vec<Color> = palette.as_chunks().0.to_vec();
            let depth = frame.bit_depth as usize;
            let mask = u8::MAX >> (8 - depth);
            let indices: Vec<u8> = data
                .chunks(frame.line_size)
                .flat_map(|line| {
                    (0..width).map(move |x| {
                        let bit = x * depth;
                        line[bit / 8] >> (8 - depth - bit % 8) & mask
                    })
                })
                .collect();
            let alpha = info.trns.as_deref().unwrap_or_default();
            for &index in &indices {
                let index = usize::from(index);
                if index >= palette.len() {
                    return Err(DAMAGED);
                }
                if alpha.get(index).is_some_and(|&alpha| alpha != 0xFF) {
                    return Err(TRANSPARENT);
                }
            }
            Pixels::Indexed { palette, indices }
        }
        ColorType::Grayscale => Pixels::Indexed {
            palette: gray(),
            indices: data.to_vec(),
        },
        ColorType::GrayscaleAlpha => Pixels::Indexed {
            palette: gray(),
            indices: opaque(data.as_chunks().0, |&[value, alpha]| (value, alpha))?,
        },
        ColorType::Rgb => Pixels::Direct(data.as_chunks().0.to_vec()),
        ColorType::Rgba => Pixels::Direct(opaque(data.as_chunks().0, |&[r, g, b, alpha]| {
            ([r, g, b], alpha)
        })?),
    };
    let picture = Picture {
        width,
        height,
        pixels,
        cinemascope: false,
    };
    Ok((picture, original(file)))
}

/// Returns whether a file is a PNG file.
pub(super) fn is_png(file: &[u8]) -> bool {
    file.starts_with(SIGNATURE)
}

/// Returns the width and the height in the header.
pub(super) fn size(file: &[u8]) -> Option<(usize, usize)> {
    let side = |at| {
        let bytes = file.get(at..)?.first_chunk()?;
        usize::try_from(u32::from_be_bytes(*bytes)).ok()
    };
    Some((side(16)?, side(20)?))
}

/// Adds the original resource to a file, and changes nothing else.
pub(super) fn with_original(file: &[u8], original: &[u8]) -> Result<Vec<u8>> {
    let size = u32::try_from(original.len()).map_err(|_| Error::TooLarge("size of the picture"))?;
    let (header, rest) = file.split_at_checked(HEADER_END).ok_or(DAMAGED)?;
    let content = [&ORIGINAL.0, original].concat();
    let checksum = crc32fast::hash(&content).to_be_bytes();
    Ok([header, &size.to_be_bytes(), &content, &checksum, rest].concat())
}

/// Removes the original resource from a file.
pub(super) fn without_original(file: &[u8]) -> Vec<u8> {
    match find_original(file) {
        Some(chunk) => [&file[..chunk.start], &file[chunk.end..]].concat(),
        None => file.to_vec(),
    }
}

/// Removes the alpha channel, which must be opaque everywhere.
fn opaque<P, T>(pixels: &[P], split: impl Fn(&P) -> (T, u8)) -> Result<Vec<T>> {
    pixels
        .iter()
        .map(|pixel| match split(pixel) {
            (value, 0xFF) => Ok(value),
            _ => Err(TRANSPARENT),
        })
        .collect()
}

/// Returns the original resource.
fn original(file: &[u8]) -> Option<Vec<u8>> {
    let chunk = find_original(file)?;
    Some(file[chunk.start + 8..chunk.end - 4].to_vec())
}

/// Finds the chunk with the original resource.
fn find_original(file: &[u8]) -> Option<Range<usize>> {
    let mut start = SIGNATURE.len();
    loop {
        let (size, rest) = file.get(start..)?.split_first_chunk::<4>()?;
        let size = usize::try_from(u32::from_be_bytes(*size)).ok()?;
        let end = start.checked_add(size)?.checked_add(CHUNK_FRAME)?;
        if rest.starts_with(&ORIGINAL.0) {
            return (end <= file.len()).then_some(start..end);
        }
        start = end;
    }
}
