//! Reads BMP files, which the original Atque writes.

use super::{Color, Picture, Pixels};
use crate::{Error, Result};

const DAMAGED: Error = Error::Invalid("not a valid BMP file");
/// Size of the header of the file, before the header of the image.
const FILE_HEADER_SIZE: usize = 14;

/// Returns whether a file is a BMP file.
pub(super) fn is_bmp(file: &[u8]) -> bool {
    file.starts_with(b"BM")
}

fn u16_at(file: &[u8], at: usize) -> Result<u16> {
    let bytes = file.get(at..).and_then(<[u8]>::first_chunk);
    bytes.map(|bytes| u16::from_le_bytes(*bytes)).ok_or(DAMAGED)
}

fn u32_at(file: &[u8], at: usize) -> Result<u32> {
    let bytes = file.get(at..).and_then(<[u8]>::first_chunk);
    bytes.map(|bytes| u32::from_le_bytes(*bytes)).ok_or(DAMAGED)
}

fn size_at(file: &[u8], at: usize) -> Result<usize> {
    usize::try_from(u32_at(file, at)?).map_err(|_| DAMAGED)
}

/// Reads the colors of an indexed file.
///
/// # Returns
///
/// An empty palette for a file with direct colors.
pub(super) fn palette(file: &[u8]) -> Result<Vec<Color>> {
    let header_size = size_at(file, 14)?;
    let depth = u16_at(file, 28)?;
    if !is_bmp(file) || header_size < 40 {
        return Err(DAMAGED);
    }
    if depth > 8 {
        return Ok(Vec::new());
    }
    let count = match size_at(file, 46)? {
        0 => 1 << depth,
        count => count.min(1 << depth),
    };
    let colors = header_size
        .checked_add(FILE_HEADER_SIZE)
        .and_then(|start| file.get(start..)?.get(..4 * count))
        .ok_or(DAMAGED)?;
    let colors = colors.as_chunks().0.iter();
    Ok(colors
        .map(|&[blue, green, red, _]| [red, green, blue])
        .collect())
}

/// Reads an uncompressed file. An alpha channel is ignored.
pub(super) fn read(file: &[u8]) -> Result<Picture> {
    let mut palette = palette(file)?;
    let signed = |at| u32_at(file, at).map(|value| value as i32);
    let width = usize::try_from(signed(18)?).map_err(|_| DAMAGED)?;
    // A negative height means that the first row is at the top.
    let (from_top, height) = (signed(22)? < 0, signed(22)?.unsigned_abs() as usize);
    let depth = usize::from(u16_at(file, 28)?);
    let masks = match (depth, u32_at(file, 30)?) {
        (1 | 4 | 8, 0) => [0; 3],
        (16, 0) => [0x7C00, 0x03E0, 0x001F],
        (24 | 32, 0) => [0xFF_0000, 0xFF00, 0xFF],
        (16 | 32, 3) => [u32_at(file, 54)?, u32_at(file, 58)?, u32_at(file, 62)?],
        _ => return Err(Error::Unsupported("compressed BMP files")),
    };
    if width == 0 || height == 0 {
        return Err(Error::Invalid("picture without an area"));
    }
    // Rows are padded to four bytes.
    let row = width.checked_mul(depth).ok_or(DAMAGED)?.div_ceil(32) * 4;
    let size = row.checked_mul(height).ok_or(DAMAGED)?;
    let data = file
        .get(size_at(file, 10)?..)
        .and_then(|data| data.get(..size))
        .ok_or(DAMAGED)?;
    let rows = data.chunks(row);
    let rows: Vec<_> = if from_top {
        rows.collect()
    } else {
        rows.rev().collect()
    };

    let pixels = if depth <= 8 {
        let mask = u8::MAX >> (8 - depth);
        let indices: Vec<u8> = rows
            .iter()
            .flat_map(|row| {
                (0..width).map(move |x| {
                    let bit = x * depth;
                    row[bit / 8] >> (8 - depth - bit % 8) & mask
                })
            })
            .collect();
        let used = indices.iter().max().map_or(0, |&max| usize::from(max) + 1);
        palette.resize(palette.len().max(used), [0; 3]);
        Pixels::Indexed { palette, indices }
    } else {
        let bytes = depth / 8;
        let colors = rows.iter().flat_map(|row| {
            row.chunks_exact(bytes).take(width).map(|pixel| {
                let mut value = [0; 4];
                value[..bytes].copy_from_slice(pixel);
                masks.map(|mask| channel(u32::from_le_bytes(value), mask))
            })
        });
        Pixels::Direct(colors.collect())
    };
    Ok(Picture {
        width,
        height,
        pixels,
        cinemascope: false,
    })
}

/// Returns the part of a pixel in a mask, scaled to 8 bits.
fn channel(pixel: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let (value, max) = (u64::from((pixel & mask) >> shift), u64::from(mask >> shift));
    (value * 255 / max) as u8
}
