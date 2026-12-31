//! Reads the size of JPEG files, which are stored without a conversion.

/// Returns whether a file is a JPEG file.
pub(super) fn is_jpeg(file: &[u8]) -> bool {
    file.starts_with(&[0xFF, 0xD8, 0xFF])
}

/// Returns the width and the height of a JPEG file.
pub(super) fn size(file: &[u8]) -> Option<(usize, usize)> {
    if !is_jpeg(file) {
        return None;
    }
    let mut rest = file.get(2..)?;
    loop {
        match *rest {
            // Any number of these can come before a marker.
            [0xFF, 0xFF, ..] => rest = &rest[1..],
            // The start of a frame, but not tables with a similar number.
            [0xFF, 0xC0..=0xCF, ..] if !matches!(rest[1], 0xC4 | 0xC8 | 0xCC) => {
                let side = |at| {
                    let bytes = rest.get(at..)?.first_chunk()?;
                    Some(usize::from(u16::from_be_bytes(*bytes)))
                };
                return Some((side(7)?, side(5)?));
            }
            [0xFF, _, high, low, ..] => {
                let length = usize::from(u16::from_be_bytes([high, low]));
                rest = rest.get(2 + length..)?;
            }
            _ => return None,
        }
    }
}
