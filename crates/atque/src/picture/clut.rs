//! Converts `clut` resources to `.act` files of Photoshop and back.

use super::Color;
use super::{bmp, pict};
use crate::{Error, Result};

/// Size of the layout of the Windows 95 version.
const WINDOWS_SIZE: usize = 6 + 256 * 6;
const COLORS_SIZE: usize = 256 * 3;

/// Colors of a resource or a file.
struct Table {
    /// Number of colors in the header, which can be wrong.
    count: u16,
    colors: Vec<Color>,
}

impl Table {
    fn read(resource: &[u8]) -> Result<Self> {
        if resource.len() != WINDOWS_SIZE {
            let colors = pict::read_clut(resource)?;
            let count = colors.len() as u16;
            return Ok(Self { count, colors });
        }
        let colors = resource[6..].as_chunks().0.iter();
        Ok(Self {
            count: u16::from_be_bytes([resource[0], resource[1]]),
            colors: colors.map(|&[r, _, g, _, b, _]| [r, g, b]).collect(),
        })
    }

    /// Writes the layout of the Windows 95 version, which has 256 colors.
    fn to_windows(&self) -> Vec<u8> {
        let mut clut = self.count.to_be_bytes().to_vec();
        clut.extend([0; 4]);
        let wide = |color: &Color| color.map(|value| [value; 2]).concat();
        clut.extend(self.colors.iter().flat_map(wide));
        clut.resize(WINDOWS_SIZE, 0);
        clut
    }

    /// Writes the layout of Mac OS.
    fn to_mac(&self) -> Vec<u8> {
        // An empty table cannot be stored.
        let count = match usize::from(self.count) {
            0 => self.colors.len(),
            count => count.min(self.colors.len()),
        };
        [&[0; 4][..], &pict::color_table(&self.colors[..count])].concat()
    }
}

/// Converts a resource to an `.act` file.
///
/// # Arguments
///
/// * `resource` - The `clut` resource.
/// * `is_mac` - Whether it is in a resource fork, see [`to_mac`].
///
/// # Errors
///
/// Fails if converting the file back would give another resource.
pub(crate) fn to_act(resource: &[u8], is_mac: bool) -> Result<Vec<u8>> {
    let table = Table::read(resource)?;
    let mut file = table.colors.as_flattened().to_vec();
    file.resize(COLORS_SIZE, 0);
    file.extend(table.count.to_be_bytes());
    // The transparent color.
    file.extend([0; 2]);
    let copy = from_file(&file)?;
    let copy = if is_mac { to_mac(&copy)? } else { copy };
    if copy != resource {
        return Err(Error::Unsupported(
            "color tables with more than the colors of an .act file",
        ));
    }
    Ok(file)
}

/// Converts an `.act` file, or the palette of a BMP file, to a resource in the
/// layout of the Windows 95 version.
///
/// # Errors
///
/// Fails if the file is damaged or has no palette.
pub(crate) fn from_file(file: &[u8]) -> Result<Vec<u8>> {
    if bmp::is_bmp(file) && file.len() != COLORS_SIZE && file.len() != COLORS_SIZE + 4 {
        let colors = bmp::palette(file)?;
        if colors.is_empty() {
            return Err(Error::Invalid("picture without a palette"));
        }
        return Ok(Table { count: 256, colors }.to_windows());
    }
    let colors = file
        .get(..COLORS_SIZE)
        .ok_or(Error::OutOfBounds("colors"))?;
    let count = match file.get(COLORS_SIZE..COLORS_SIZE + 2) {
        Some(count) => u16::from_be_bytes([count[0], count[1]]).min(256),
        None => 256,
    };
    let colors = colors.as_chunks().0.to_vec();
    Ok(Table { count, colors }.to_windows())
}

/// Converts a resource to the layout of Mac OS, for a resource fork.
pub(crate) fn to_mac(resource: &[u8]) -> Result<Vec<u8>> {
    Table::read(resource).map(|table| table.to_mac())
}

/// Writes a resource with a palette, in the same layout as the old one.
pub(crate) fn with_palette(old: &[u8], palette: &[Color]) -> Vec<u8> {
    let table = |count| Table {
        count,
        colors: palette.to_vec(),
    };
    if old.len() == WINDOWS_SIZE {
        table(256).to_windows()
    } else {
        table(palette.len() as u16).to_mac()
    }
}
