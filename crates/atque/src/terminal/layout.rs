//! Number of lines that the text of a group takes up in the game.
//!
//! The games calculate it themselves in single-player games and use the stored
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
    let lines = match group.kind {
        1..=3 => 0,
        4 => count(text, FULL_WIDTH, encoding),
        8 | 12 if group.flags & super::text::CENTER == 0 => count(text, HALF_WIDTH, encoding),
        _ => 1,
    };
    i16::try_from(lines).unwrap_or(i16::MAX)
}

/// Counts the lines of text that is wrapped to a width.
fn count(text: &[u8], width: u32, encoding: TextEncoding) -> usize {
    let mut lines = 0;
    let mut rest = text;
    while !rest.is_empty() {
        rest = &rest[line_length(rest, width, encoding)..];
        lines += 1;
    }
    lines
}

/// Returns the length of the first line in bytes, which is at least 1.
///
/// The line ends after the character that reaches the width, or goes back to the
/// last space or sign where it may break. Like Aleph One JP, it does not go back
/// past a full-width character, even if that splits a word.
fn line_length(text: &[u8], width: u32, encoding: TextEncoding) -> usize {
    let mut position = 0;
    let mut used = 0;
    let mut end = 0;
    while used < width {
        match text.get(position) {
            None => return position,
            Some(b'\r') => return position + 1,
            Some(&first) => {
                let (length, advance) = character(first, encoding);
                position = text.len().min(position + length);
                used += advance;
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

/// Returns the length in bytes and the width in pixels of a character.
///
/// The widths are those of the terminal fonts at 12 points: Source Han Mono in
/// Aleph One JP, where a half-width character is two thirds as wide as a
/// full-width one, and Courier Prime in the English version.
fn character(first: u8, encoding: TextEncoding) -> (usize, u32) {
    match (encoding, first) {
        (TextEncoding::MacRoman, _) => (1, 7),
        (TextEncoding::ShiftJis, 0x81..=0x9F | 0xE0..=0xFC) => (2, 12),
        (TextEncoding::Utf8, 0xC0..=0xDF) => (2, 12),
        (TextEncoding::Utf8, 0xE0..=0xEF) => (3, 12),
        (TextEncoding::Utf8, 0xF0..=0xFF) => (4, 12),
        _ => (1, 8),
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
            assert_eq!(count(&bytes, HALF_WIDTH, encoding), expected, "{text}");
        }
    }
}
