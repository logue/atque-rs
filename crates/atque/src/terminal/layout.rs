//! Lines that the text of a group takes up in the game.
//!
//! The games calculate their number themselves in single-player games and use the stored
//! number only in network games.

use super::Group;
use crate::encoding::TextEncoding;

/// Width of the text in an `INFORMATION` group, in pixels.
const FULL_WIDTH: u32 = 514;
/// Width of the text next to a picture, in pixels.
const HALF_WIDTH: u32 = 307;

/// Calculates the number of lines of a group.
///
/// # Arguments
///
/// * `group` - The group; its own line count is not used.
/// * `text` - Text of the group, up to the NUL.
/// * `encoding` - Encoding of the text.
pub(super) fn line_count(group: &Group, text: &[u8], encoding: TextEncoding) -> i16 {
    let lines = match (group.kind, width(group)) {
        (1..=3, _) => 0,
        (_, None) => 1,
        (_, Some(width)) => wrap(text, width, encoding).count(),
    };
    i16::try_from(lines).unwrap_or(i16::MAX)
}

/// Returns the length of each line of a group in bytes, with its line end.
///
/// # Arguments
///
/// The same as for [`line_count`].
pub(super) fn line_lengths<'a>(
    group: &Group,
    text: &'a [u8],
    encoding: TextEncoding,
) -> impl Iterator<Item = usize> + use<'a> {
    // The games do not wrap the text of other groups.
    wrap(text, width(group).unwrap_or(u32::MAX), encoding)
}

/// Returns the width that the text of a group is wrapped to, if it is wrapped.
fn width(group: &Group) -> Option<u32> {
    match group.kind {
        4 => Some(FULL_WIDTH),
        8 | 12 if group.flags & super::text::CENTER == 0 => Some(HALF_WIDTH),
        _ => None,
    }
}

/// Wraps text to a width, and returns the length of each line in bytes.
fn wrap(text: &[u8], width: u32, encoding: TextEncoding) -> impl Iterator<Item = usize> + use<'_> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let length = line_length(rest, width, encoding);
        rest = &rest[length..];
        Some(length)
    })
}

/// Returns the length of the first line in bytes, which is at least 1.
///
/// The line ends after the character that reaches the width, or goes back to the
/// last space or sign where it may break. Like Aleph One JP, it does not go back
/// past a full-width character, even if that splits a word.
fn line_length(text: &[u8], width: u32, encoding: TextEncoding) -> usize {
    let (half, full) = encoding.character_widths();
    let mut position = 0;
    let mut used = 0;
    let mut end = 0;
    while used < width {
        match text.get(position) {
            None => return position,
            Some(b'\r') => return position + 1,
            Some(&first) => {
                let length = encoding.character_length(first);
                position = text.len().min(position + length);
                used += if length > 1 { full } else { half };
                if length > 1 {
                    end = 0;
                } else if b" &*+-\\<=>/^|".contains(&first) {
                    end = position;
                }
            }
        }
    }
    match text.get(position) {
        None => position,
        Some(b'\r') => position + 1,
        Some(_) if end > 0 => end,
        Some(_) => position,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TextEncoding::{MacRoman, ShiftJis, Utf8};

    #[test]
    fn lines_are_wrapped() {
        // 307 pixels are 44 characters of 7 pixels, 39 of 8 and 26 of 12, each
        // including the one that reaches the width.
        for (text, encoding, expected) in [
            (String::new(), MacRoman, 0),
            ("\r\r".to_owned(), MacRoman, 2),
            ("a".repeat(44), MacRoman, 1),
            ("a".repeat(45), MacRoman, 2),
            ("a".repeat(44) + "\r", MacRoman, 1),
            ("a".repeat(39), ShiftJis, 1),
            ("a".repeat(40), ShiftJis, 2),
            ("あ".repeat(26), ShiftJis, 1),
            ("あ".repeat(27), ShiftJis, 2),
            ("あ".repeat(27), Utf8, 2),
            // The second word moves to the next line as a whole.
            (
                format!("{} {}", "a".repeat(30), "b".repeat(44)),
                MacRoman,
                2,
            ),
            (
                format!("a {}{}", "あ".repeat(20), "b".repeat(20)),
                ShiftJis,
                2,
            ),
        ] {
            let bytes = encoding.encode(&text).unwrap();
            assert_eq!(
                wrap(&bytes, HALF_WIDTH, encoding).count(),
                expected,
                "{text}"
            );
        }
    }
}
