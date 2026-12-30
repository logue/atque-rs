//! `STR#` resources: lists of strings, such as error messages.
//!
//! The text form is UTF-8 with one string per line. Inside a string, `\r`,
//! `\n` and `\\` stand for the line breaks and the backslash.

use crate::bytes::{array, slice};
use crate::encoding::TextEncoding;
use crate::{Error, Result};

/// Longest string in bytes: its length is stored in one byte.
const MAX_LENGTH: usize = 255;

/// Converts the data of a `STR#` resource to text.
///
/// # Arguments
///
/// * `data` - Data of the resource.
/// * `encoding` - Encoding of the strings in the resource.
///
/// # Returns
///
/// The strings, each followed by a line feed.
///
/// # Errors
///
/// Fails if the data ends early, if other data follows the strings, or if a
/// string is not valid in the encoding. The offset in [`Error::Undecodable`]
/// counts from the start of the data.
///
/// # Examples
///
/// ```
/// use atque::{encoding::TextEncoding, str_list};
///
/// let data = b"\x00\x02\x02OK\x04\x93\xfa\x96\x7b";
/// let text = str_list::to_text(data, TextEncoding::ShiftJis)?;
/// assert_eq!(text, "OK\n日本\n");
/// assert_eq!(str_list::from_text(&text, TextEncoding::ShiftJis)?, data);
/// # Ok::<(), atque::Error>(())
/// ```
pub fn to_text(data: &[u8], encoding: TextEncoding) -> Result<String> {
    const PART: &str = "string list";
    let count = u16::from_be_bytes(array(data, 0, PART)?);
    let mut position = 2;
    let mut text = String::new();
    for _ in 0..count {
        let [length] = array(data, position, PART)?;
        let start = position + 1;
        let bytes = slice(data, start, usize::from(length), PART)?;
        position = start + bytes.len();
        let string = encoding.decode(bytes).map_err(|error| match error {
            Error::Undecodable { encoding, offset } => Error::Undecodable {
                encoding,
                offset: start + offset,
            },
            other => other,
        })?;
        for character in string.chars() {
            match character {
                '\\' => text.push_str("\\\\"),
                '\r' => text.push_str("\\r"),
                '\n' => text.push_str("\\n"),
                _ => text.push(character),
            }
        }
        text.push('\n');
    }
    if position != data.len() {
        return Err(Error::Invalid("data after the last string of a list"));
    }
    Ok(text)
}

/// Converts text to the data of a `STR#` resource.
///
/// Lines may end with LF or CR LF, the last line end may be missing, and a
/// byte order mark is ignored, since text editors change these.
///
/// # Arguments
///
/// * `text` - One string per line, as written by [`to_text`].
/// * `encoding` - Encoding of the strings in the resource.
///
/// # Errors
///
/// All of them name the line: [`Error::Unencodable`] for a character that the
/// encoding does not have, [`Error::StringTooLong`] for a string of more than
/// 255 bytes, and [`Error::InvalidEscape`] for a backslash that is not part of
/// `\r`, `\n` or `\\`. More than 65535 strings are [`Error::TooLarge`].
pub fn from_text(text: &str, encoding: TextEncoding) -> Result<Vec<u8>> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    // Checks the text as a whole, so that errors have its line and column.
    encoding.encode(text)?;

    let mut data = vec![0; 2];
    let mut count = 0_u16;
    for (index, line) in text.lines().enumerate() {
        let string = encoding.encode(&unescape(line, index + 1)?)?;
        let length = u8::try_from(string.len()).map_err(|_| Error::StringTooLong {
            line: index + 1,
            length: string.len(),
            limit: MAX_LENGTH,
        })?;
        data.push(length);
        data.extend(string);
        count = count.checked_add(1).ok_or(Error::TooLarge("string list"))?;
    }
    data[..2].copy_from_slice(&count.to_be_bytes());
    Ok(data)
}

/// Replaces the escapes in a line by the characters they stand for.
fn unescape(line: &str, number: usize) -> Result<String> {
    let mut string = String::with_capacity(line.len());
    let mut characters = line.chars().enumerate();
    while let Some((index, character)) = characters.next() {
        if character != '\\' {
            string.push(character);
            continue;
        }
        string.push(match characters.next() {
            Some((_, '\\')) => '\\',
            Some((_, 'r')) => '\r',
            Some((_, 'n')) => '\n',
            _ => {
                return Err(Error::InvalidEscape {
                    line: number,
                    column: index + 1,
                });
            }
        });
    }
    Ok(string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use TextEncoding::{MacRoman, ShiftJis};

    /// Builds the data of a list.
    fn list(strings: &[&[u8]]) -> Vec<u8> {
        let mut data = (strings.len() as u16).to_be_bytes().to_vec();
        for string in strings {
            data.push(string.len() as u8);
            data.extend(*string);
        }
        data
    }

    #[test]
    fn strings_survive() {
        let long = [b'a'; 255];
        // The second byte of 0x95 0x5C is that of a backslash.
        let lists: [&[&[u8]]; 5] = [
            &[],
            &[b""],
            &[b"", b"a", b""],
            &[b"a\\r\r\n\tb", b"\x95\x5c", b"\\"],
            &[&long],
        ];
        for strings in lists {
            let data = list(strings);
            let text = to_text(&data, ShiftJis).unwrap();
            assert_eq!(text.matches('\n').count(), strings.len());
            assert_eq!(from_text(&text, ShiftJis).unwrap(), data);
        }
    }

    #[test]
    fn changes_by_editors_are_accepted() {
        let expected = list(&[b"a", b"", b"b"]);
        for text in ["a\n\nb\n", "a\n\nb", "\u{FEFF}a\r\n\r\nb\r\n"] {
            assert_eq!(from_text(text, ShiftJis).unwrap(), expected);
        }
    }

    #[test]
    fn errors_name_the_line() {
        // 128 full-width characters are 256 bytes.
        let text = format!("a\n{}\n", "あ".repeat(128));
        assert_eq!(
            from_text(&text, ShiftJis),
            Err(Error::StringTooLong {
                line: 2,
                length: 256,
                limit: 255,
            })
        );
        assert_eq!(
            from_text("a\nb\\r\\t", ShiftJis),
            Err(Error::InvalidEscape { line: 2, column: 4 })
        );
        assert!(from_text("a\\", ShiftJis).is_err());
        assert_eq!(
            from_text("a\nb\\r한", ShiftJis),
            Err(Error::Unencodable {
                encoding: ShiftJis,
                character: '한',
                line: 2,
                column: 4,
            })
        );
        assert_eq!(
            from_text(&"\n".repeat(65536), ShiftJis),
            Err(Error::TooLarge("string list"))
        );
    }

    #[test]
    fn damaged_lists_are_errors() {
        let data = list(&[b"ab", b"c"]);
        for length in 0..data.len() {
            assert!(to_text(&data[..length], MacRoman).is_err(), "{length}");
        }
        assert!(to_text(&[&data[..], b"\0"].concat(), MacRoman).is_err());
        assert_eq!(
            to_text(&list(&[b"ab", b"c\xff"]), ShiftJis),
            Err(Error::Undecodable {
                encoding: ShiftJis,
                offset: 7,
            })
        );
    }
}
