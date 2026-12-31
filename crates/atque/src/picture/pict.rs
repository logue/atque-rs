//! Reads and writes `PICT` resources that hold a single bitmap.

use super::{Color, DOUBLE_WIDTH, FRAME_WIDTH, Picture, Pixels, png};
use crate::bytes::{array, slice};
use crate::{Error, Result};

/// Opcode of a compressed QuickTime image.
const QUICKTIME: u16 = 0x8200;
/// Size of the parameters and the image description before the image.
const QUICKTIME_HEADER_SIZE: usize = 68 + DESCRIPTION_SIZE;
const DESCRIPTION_SIZE: usize = 86;
/// Code of QuickTime for a high quality.
const HIGH_QUALITY: [u8; 4] = [0, 0, 3, 0];

const PICT: &str = "picture data";
/// Version 2 of the format.
const VERSION: [u8; 4] = [0, 0x11, 0x02, 0xFF];
/// 72 dots per inch, as a fixed point number.
const RESOLUTION: [u8; 4] = [0, 72, 0, 0];
/// Rows with fewer bytes are not compressed.
const MIN_PACKED_ROW: usize = 8;
/// Rows with more bytes have a size of two bytes.
const MAX_SHORT_ROW: usize = 250;
const TOO_LARGE: Error = Error::TooLarge("size of the picture");
/// The highest two bits of the row size are flags.
const MAX_ROW: usize = 0x3FFF;

/// Reads values one after another.
struct Reader<'a> {
    data: &'a [u8],
    position: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let bytes = slice(self.data, self.position, len, PICT)?;
        self.position += len;
        Ok(bytes)
    }

    fn u16(&mut self) -> Result<u16> {
        let value = array(self.data, self.position, PICT)?;
        self.position += 2;
        Ok(u16::from_be_bytes(value))
    }

    fn size(&mut self) -> Result<usize> {
        self.u16().map(usize::from)
    }

    fn rectangle(&mut self) -> Result<Rectangle> {
        let mut side = || self.u16().map(|value| i32::from(value as i16));
        Ok(Rectangle {
            top: side()?,
            left: side()?,
            bottom: side()?,
            right: side()?,
        })
    }
}

/// Rectangle of QuickDraw.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Rectangle {
    top: i32,
    left: i32,
    bottom: i32,
    right: i32,
}

impl Rectangle {
    /// Returns the width and the height.
    fn size(self) -> Result<(usize, usize)> {
        let length = |start: i32, end: i32| {
            usize::try_from(end - start)
                .ok()
                .filter(|&length| length > 0)
                .ok_or(Error::Invalid("picture without an area"))
        };
        Ok((
            length(self.left, self.right)?,
            length(self.top, self.bottom)?,
        ))
    }
}

/// Reads a picture.
///
/// # Returns
///
/// The picture, and the PNG file in the resource if it was embedded.
///
/// # Errors
///
/// [`Error::Unsupported`] if it is not a single bitmap that fills the frame,
/// because a PNG would lose something.
pub(super) fn read(resource: &[u8]) -> Result<(Picture, Option<&[u8]>)> {
    let mut reader = Reader {
        data: resource,
        position: 2,
    };
    let frame = reader.rectangle()?;
    if reader.take(4)? != VERSION {
        return Err(Error::Unsupported("pictures of version 1"));
    }
    let mut picture = None;
    loop {
        // Opcodes are aligned to two bytes.
        reader.position += reader.position % 2;
        let opcode = reader.u16()?;
        match opcode {
            0x00FF => break,
            0x0098 | 0x009A if picture.is_none() => {
                picture = Some((read_bitmap(&mut reader, opcode == 0x009A, frame)?, None));
            }
            QUICKTIME if picture.is_none() => {
                let size = u32::from_be_bytes(array(resource, reader.position, PICT)?);
                reader.take(4)?;
                let size = usize::try_from(size).map_err(|_| Error::OutOfBounds(PICT))?;
                let file = embedded_file(reader.take(size)?, frame)?;
                picture = Some((png::read(file)?.0, Some(file)));
            }
            0x0098..=0x009B | QUICKTIME => {
                return Err(Error::Unsupported("pictures with several parts or a mask"));
            }
            0x0001 => {
                let size = reader.size()?;
                if size != 10 {
                    return Err(Error::Unsupported("pictures with a mask"));
                }
                reader.take(size - 2)?;
            }
            0x00A1 => {
                reader.take(2)?;
                let size = reader.size()?;
                reader.take(size)?;
            }
            _ => {
                let size = state_size(opcode)
                    .ok_or(Error::Unsupported("pictures with drawing commands"))?;
                reader.take(size)?;
            }
        }
    }
    picture.ok_or(Error::Unsupported("pictures without a bitmap"))
}

/// Returns the width of the frame in the header, or `None` if it is damaged.
pub(super) fn frame_width(resource: &[u8]) -> Option<usize> {
    let side = |offset| array(resource, offset, PICT).map(i16::from_be_bytes).ok();
    usize::try_from(i32::from(side(8)?) - i32::from(side(4)?)).ok()
}

/// Changes the right side of the frame. [`frame_width`] must have succeeded.
pub(super) fn set_frame_width(resource: &mut [u8], width: usize) {
    let left = u16::from_be_bytes([resource[4], resource[5]]);
    let right = left.wrapping_add(width as u16);
    resource[8..10].copy_from_slice(&right.to_be_bytes());
}

/// Returns the PNG file in a QuickTime image that [`write_embedded`] wrote.
fn embedded_file(image: &[u8], frame: Rectangle) -> Result<&[u8]> {
    const OTHER: Error = Error::Unsupported("QuickTime pictures without a PNG file");
    let (width, height) = frame.size()?;
    let file = image.get(QUICKTIME_HEADER_SIZE..).ok_or(OTHER)?;
    if !png::is_png(file)
        || quicktime_header(file.len(), width, height)? != image[..QUICKTIME_HEADER_SIZE]
    {
        return Err(OTHER);
    }
    if png::size(file) != Some((width, height)) {
        return Err(Error::Unsupported("pictures that are cropped or scaled"));
    }
    Ok(file)
}

/// Returns the size of the data of an opcode that draws nothing by itself.
fn state_size(opcode: u16) -> Option<usize> {
    Some(match opcode {
        0x0000 | 0x001C | 0x001E => 0,
        0x0003..=0x0005 | 0x0008 | 0x000D | 0x0015 | 0x0016 | 0x00A0 => 2,
        0x0006 | 0x0007 | 0x000B | 0x000E | 0x000F => 4,
        0x001A | 0x001B | 0x001D | 0x001F => 6,
        0x0002 | 0x0009 | 0x000A | 0x0010 => 8,
        0x0C00 => 24,
        _ => return None,
    })
}

fn read_bitmap(reader: &mut Reader, direct: bool, frame: Rectangle) -> Result<Picture> {
    if direct {
        reader.take(4)?;
    }
    let row = reader.size()?;
    let has_pixmap = row & 0x8000 != 0;
    let row = row & MAX_ROW;
    let bounds = reader.rectangle()?;
    let (width, height) = bounds.size()?;
    let (mut packing, mut depth, mut components) = (0, 1, 1);
    if has_pixmap || direct {
        reader.take(2)?;
        packing = reader.u16()?;
        reader.take(14)?;
        depth = reader.size()?;
        components = reader.size()?;
        reader.take(14)?;
    }
    if !matches!((direct, depth), (false, 1 | 2 | 4 | 8) | (true, 16 | 32)) {
        return Err(Error::Invalid("unknown color depth of a picture"));
    }
    let mut palette = if direct {
        Vec::new()
    } else if has_pixmap {
        reader.take(4)?;
        read_color_table(reader)?
    } else {
        vec![[0xFF; 3], [0; 3]]
    };
    let source = reader.rectangle()?;
    let target = reader.rectangle()?;
    let mode = reader.u16()?;
    // Copying, with or without dithering.
    if mode & !0x40 != 0 {
        return Err(Error::Unsupported("pictures with a transfer mode"));
    }
    let cinemascope = width == DOUBLE_WIDTH && frame.size()?.0 != width;
    // What Cinemascope does to the target does not matter to the pixels.
    if source != bounds || (!cinemascope && target != frame) || target.size()? != source.size()? {
        return Err(Error::Unsupported("pictures that are cropped or scaled"));
    }
    if row < (width * depth).div_ceil(8) {
        return Err(Error::Invalid("rows of a picture are too short"));
    }

    let mut indices = Vec::new();
    let mut colors = Vec::new();
    for _ in 0..height {
        let line = read_row(reader, row, packing, depth)?;
        let short = Error::OutOfBounds(PICT);
        match depth {
            16 => {
                let line = line.get(..2 * width).ok_or(short)?;
                colors.extend(line.as_chunks().0.iter().map(|&pixel| {
                    let pixel = u16::from_be_bytes(pixel);
                    [10, 5, 0].map(|shift| {
                        let value = (pixel >> shift & 0x1F) as u8;
                        value << 3 | value >> 2
                    })
                }));
            }
            32 if row < MIN_PACKED_ROW || packing == 1 => {
                let line = line.get(..4 * width).ok_or(short)?;
                colors.extend(line.as_chunks().0.iter().map(|&[_, r, g, b]| [r, g, b]));
            }
            32 if packing == 2 => {
                let line = line.get(..3 * width).ok_or(short)?;
                colors.extend_from_slice(line.as_chunks().0);
            }
            32 => {
                // One plane for each component. An unused one comes first.
                let planes = components.clamp(3, 4);
                let stride = line.len() / planes;
                if stride < width {
                    return Err(short);
                }
                let first = (planes - 3) * stride;
                colors.extend(
                    (first..first + width)
                        .map(|x| [line[x], line[x + stride], line[x + 2 * stride]]),
                );
            }
            _ => {
                let line = line.get(..(width * depth).div_ceil(8)).ok_or(short)?;
                let mask = u8::MAX >> (8 - depth);
                indices.extend((0..width).map(|x| {
                    let bit = x * depth;
                    line[bit / 8] >> (8 - depth - bit % 8) & mask
                }));
            }
        }
    }
    let pixels = if direct {
        Pixels::Direct(colors)
    } else {
        // Colors that the table does not have are black.
        let used = indices.iter().max().map_or(0, |&max| usize::from(max) + 1);
        palette.resize(palette.len().max(used), [0; 3]);
        Pixels::Indexed { palette, indices }
    };
    Ok(Picture {
        width,
        height,
        pixels,
        cinemascope,
    })
}

/// Reads the flags, the size and the entries of a color table.
fn read_color_table(reader: &mut Reader) -> Result<Vec<Color>> {
    let in_order = reader.u16()? & 0x8000 != 0;
    let count = reader.size()? + 1;
    let mut palette = Vec::new();
    for position in 0..count {
        let index = reader.size()?;
        let index = if in_order { position } else { index };
        let color = [reader.u16()?, reader.u16()?, reader.u16()?];
        if index > 0xFF {
            return Err(Error::Invalid("color table with more than 256 colors"));
        }
        if index >= palette.len() {
            palette.resize(index + 1, [0; 3]);
        }
        palette[index] = color.map(|value| (value >> 8) as u8);
    }
    Ok(palette)
}

/// Reads a `clut` resource of Mac OS, which has a seed before the color table.
pub(super) fn read_clut(resource: &[u8]) -> Result<Vec<Color>> {
    read_color_table(&mut Reader {
        data: resource,
        position: 4,
    })
    .map_err(|error| match error {
        Error::OutOfBounds(_) => Error::OutOfBounds("color table"),
        error => error,
    })
}

/// Writes what [`read_color_table`] reads.
pub(super) fn color_table(palette: &[Color]) -> Vec<u8> {
    let last = palette.len().saturating_sub(1) as u16;
    let mut table = vec![0, 0];
    table.extend(last.to_be_bytes());
    for (index, color) in (0_u16..).zip(palette) {
        table.extend(index.to_be_bytes());
        table.extend(color.iter().flat_map(|&value| [value; 2]));
    }
    table
}

/// Reads and unpacks a row.
fn read_row(reader: &mut Reader, row: usize, packing: u16, depth: usize) -> Result<Vec<u8>> {
    if row < MIN_PACKED_ROW || packing == 1 {
        return Ok(reader.take(row)?.to_vec());
    }
    if packing == 2 && depth == 32 {
        return Ok(reader.take(row / 4 * 3)?.to_vec());
    }
    let size = if row > MAX_SHORT_ROW {
        reader.size()?
    } else {
        usize::from(reader.take(1)?[0])
    };
    unpack(reader.take(size)?, if depth == 16 { 2 } else { 1 })
}

/// Unpacks PackBits with units of one or two bytes.
fn unpack(mut packed: &[u8], unit: usize) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    while let [code, rest @ ..] = packed {
        let count = usize::from(*code);
        let used = match count {
            0..=127 => {
                let used = (count + 1) * unit;
                data.extend_from_slice(slice(rest, 0, used, PICT)?);
                used
            }
            128 => 0,
            _ => {
                let value = slice(rest, 0, unit, PICT)?;
                data.extend(value.repeat(257 - count));
                unit
            }
        };
        packed = &rest[used..];
    }
    Ok(data)
}

/// Packs bytes with PackBits.
fn pack(data: &[u8]) -> Vec<u8> {
    let mut packed = Vec::new();
    let mut literal: &[u8] = &[];
    let mut rest = data;
    let flush = |literal: &[u8], packed: &mut Vec<u8>| {
        for part in literal.chunks(128) {
            packed.push((part.len() - 1) as u8);
            packed.extend_from_slice(part);
        }
    };
    let mut start = 0;
    while let [value, ..] = rest {
        let run = rest.iter().take(128).take_while(|&v| v == value).count();
        let position = data.len() - rest.len();
        if run >= 3 {
            flush(literal, &mut packed);
            packed.extend([(257 - run) as u8, *value]);
            start = position + run;
        }
        literal = &data[start..(position + run)];
        rest = &rest[run..];
    }
    flush(literal, &mut packed);
    packed
}

/// Size of what [`start`] writes.
const START_SIZE: usize = 2 + 8 + 4 + 26 + 12;

/// Writes the start of a resource: the frame, the header and the clipping region.
fn start(frame: &[u8], bounds: &[u8]) -> Vec<u8> {
    let mut data = vec![0, 0];
    data.extend(frame);
    data.extend(VERSION);
    data.extend([0x0C, 0, 0xFF, 0xFE, 0, 0]);
    data.extend([RESOLUTION, RESOLUTION].concat());
    data.extend(bounds);
    data.extend([0; 4]);
    data.extend([0, 1, 0, 10]);
    data.extend(bounds);
    data
}

/// Writes the end of a resource. The size at its start stays 0, as in real files.
fn finish(mut data: Vec<u8>) -> Vec<u8> {
    data.resize(data.len().next_multiple_of(2), 0);
    data.extend([0, 0xFF]);
    data
}

/// Returns the rectangle of a picture from the origin.
fn rectangle(width: usize, height: usize) -> Result<Vec<u8>> {
    let side = |length| i16::try_from(length).map_err(|_| TOO_LARGE);
    Ok([0, 0, side(height)?, side(width)?]
        .map(i16::to_be_bytes)
        .concat())
}

/// Writes the parameters and the description of a QuickTime image.
///
/// The codec is always `jpeg`, even if the image is a PNG file: Aleph One accepts
/// no other codec, but then tells the format by the content. The values are the
/// same as in the files of the original Atque.
fn quicktime_header(file_size: usize, width: usize, height: usize) -> Result<Vec<u8>> {
    let bounds = rectangle(width, height)?;
    let file_size = u32::try_from(file_size).map_err(|_| TOO_LARGE)?;
    let mut data = vec![0; 2];
    // The matrix that changes nothing.
    let matrix = [1 << 16, 0, 0, 0, 1 << 16, 0, 0, 0, 1 << 30];
    data.extend(matrix.map(u32::to_be_bytes).concat());
    // No matte, and the transfer mode for copying with dithering.
    data.extend([0; 4 + 8]);
    data.extend([0, 0x40]);
    data.extend(&bounds);
    data.extend(HIGH_QUALITY);
    // No mask.
    data.extend([0; 4]);

    data.extend((DESCRIPTION_SIZE as u32).to_be_bytes());
    data.extend(b"jpeg");
    data.extend([0; 20]);
    data.extend(HIGH_QUALITY);
    data.extend(&bounds[6..]);
    data.extend(&bounds[4..6]);
    data.extend([RESOLUTION, RESOLUTION].concat());
    data.extend(file_size.to_be_bytes());
    data.extend([0, 1]);
    // The name of the codec can be empty.
    data.extend([0; 32]);
    // 32 bits, without a color table.
    data.extend([0, 32, 0xFF, 0xFF]);
    Ok(data)
}

/// Returns the JPEG file in a resource, if [`write_embedded`] gives the same
/// resource for it.
pub(super) fn jpeg_file(resource: &[u8]) -> Option<&[u8]> {
    let start = START_SIZE + 6 + QUICKTIME_HEADER_SIZE;
    // The size of the opcode, which includes the header.
    let size = u32::from_be_bytes(*resource.get(START_SIZE + 2..)?.first_chunk()?);
    let end = (START_SIZE + 6).checked_add(usize::try_from(size).ok()?)?;
    let file = resource.get(start..end)?;
    let (width, height) = super::jpeg::size(file)?;
    let copy = write_embedded(file, width, height).ok()?;
    (copy == resource).then_some(file)
}

/// Writes a resource that holds a PNG or JPEG file.
///
/// # Errors
///
/// [`Error::TooLarge`] if the picture is too wide or too high.
pub(super) fn write_embedded(file: &[u8], width: usize, height: usize) -> Result<Vec<u8>> {
    let bounds = rectangle(width, height)?;
    let header = quicktime_header(file.len(), width, height)?;
    let size = u32::try_from(header.len() + file.len()).map_err(|_| TOO_LARGE)?;
    let mut data = start(&bounds, &bounds);
    data.extend(QUICKTIME.to_be_bytes());
    data.extend(size.to_be_bytes());
    data.extend(header);
    data.extend(file);
    Ok(finish(data))
}

/// Writes a picture, with 8 bits for indexed and 32 bits for direct colors.
///
/// # Errors
///
/// [`Error::TooLarge`] if the picture is too wide or too high.
pub(super) fn write(picture: &Picture) -> Result<Vec<u8>> {
    let row = match picture.pixels {
        Pixels::Indexed { .. } => picture.width.next_multiple_of(2),
        Pixels::Direct(_) => 4 * picture.width,
    };
    if row > MAX_ROW {
        return Err(TOO_LARGE);
    }
    let bounds = rectangle(picture.width, picture.height)?;
    let frame_width = if picture.cinemascope {
        FRAME_WIDTH
    } else {
        picture.width
    };
    let mut data = start(&rectangle(frame_width, picture.height)?, &bounds);

    let direct = matches!(picture.pixels, Pixels::Direct(_));
    if direct {
        data.extend([0, 0x9A, 0, 0, 0, 0xFF]);
    } else {
        data.extend([0, 0x98]);
    }
    data.extend((row as u16 | 0x8000).to_be_bytes());
    data.extend(&bounds);
    // Version, packing and packed size.
    data.extend([0, 0, 0, if direct { 4 } else { 0 }, 0, 0, 0, 0]);
    data.extend([RESOLUTION, RESOLUTION].concat());
    // Type, depth, number of components and their depth.
    data.extend(if direct {
        [0, 16, 0, 32, 0, 3, 0, 8]
    } else {
        [0, 0, 0, 8, 0, 1, 0, 8]
    });
    data.extend([0; 12]);
    if let Pixels::Indexed { palette, .. } = &picture.pixels {
        data.extend([0; 4]);
        data.extend(color_table(palette));
    }
    data.extend(&bounds);
    data.extend(&bounds);
    data.extend([0; 2]);

    for y in 0..picture.height {
        let range = y * picture.width..(y + 1) * picture.width;
        let line = match &picture.pixels {
            Pixels::Indexed { indices, .. } => {
                let mut line = indices[range].to_vec();
                line.resize(row, 0);
                line
            }
            Pixels::Direct(colors) if row < MIN_PACKED_ROW => colors[range]
                .iter()
                .flat_map(|&[r, g, b]| [0, r, g, b])
                .collect(),
            Pixels::Direct(colors) => (0..3)
                .flat_map(|plane| colors[range.clone()].iter().map(move |color| color[plane]))
                .collect(),
        };
        if row < MIN_PACKED_ROW {
            data.extend(line);
            continue;
        }
        let packed = pack(&line);
        if row > MAX_SHORT_ROW {
            data.extend((packed.len() as u16).to_be_bytes());
        } else {
            data.push(packed.len() as u8);
        }
        data.extend(packed);
    }
    Ok(finish(data))
}
