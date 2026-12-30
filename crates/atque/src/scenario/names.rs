//! File names, and the text files that list names.

use std::collections::BTreeMap;

use crate::encoding::TextEncoding;
use crate::{Error, Result};

/// Names by number, in the encoding of the game.
pub(super) type Names = BTreeMap<i16, Vec<u8>>;

/// Makes a name safe for the file systems of all operating systems.
///
/// # Returns
///
/// The same name on every system, or `fallback` if nothing is left of it.
pub(super) fn sanitize(name: &str, fallback: &str) -> String {
    let name: String = name
        .chars()
        .filter(|character| !character.is_control())
        .map(|character| match character {
            '/' | '\\' | ':' | '"' | '*' | '<' | '>' | '?' | '|' => '-',
            _ => character,
        })
        .collect();
    // Leading dots hide a file, and Windows drops dots and spaces at the end.
    let name = name.trim_start_matches('.').trim_end_matches(['.', ' ']);
    if name.is_empty() {
        return fallback.to_owned();
    }
    // Windows reserves these names, whatever extension follows.
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let stem = stem.to_ascii_uppercase();
    let numbered = |prefix| {
        stem.strip_prefix(prefix)
            .is_some_and(|rest: &str| rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit())
    };
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT")
    {
        return format!("_{name}");
    }
    name.to_owned()
}

/// Decodes a name for a file name. Falls back to Mac OS Roman, which has a
/// character for each byte, because the exact name is also stored elsewhere.
pub(super) fn decode_for_file(name: &[u8], encoding: TextEncoding) -> Result<String> {
    encoding
        .decode(name)
        .or_else(|_| TextEncoding::MacRoman.decode(name))
}

/// Returns a name without a character that is cut off at its end.
///
/// Tools that shorten a name to the size of its field can leave the first byte
/// of a wide character.
pub(super) fn without_cut_character(name: &[u8], encoding: TextEncoding) -> &[u8] {
    match encoding.decode(name) {
        Err(Error::Undecodable { offset, .. }) if name.len() - offset < 4 => {
            let start = &name[..offset];
            // Only the end may be the reason, not a byte in the middle.
            let cut = encoding != TextEncoding::ShiftJis || name.len() - offset == 1;
            if cut { start } else { name }
        }
        _ => name,
    }
}

/// Splits a number from the start of a name.
pub(super) fn leading_number(name: &str) -> Option<(i16, &str)> {
    let digits = name.strip_prefix('-').unwrap_or(name);
    let length = digits.bytes().take_while(u8::is_ascii_digit).count();
    let (number, rest) = name.split_at(name.len() - digits.len() + length);
    Some((number.parse().ok()?, rest))
}

/// Reads a file with a number, a space and a name in each line.
///
/// # Errors
///
/// [`Error::Unencodable`] with the line, or [`Error::Invalid`] for a line
/// without a number.
pub(super) fn parse_list(text: &str, encoding: TextEncoding) -> Result<Names> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    // Checks the text as a whole, so that errors have its line and column.
    encoding.encode(&text)?;
    let mut names = Names::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let (number, name) =
            leading_number(line).ok_or(Error::Invalid("line without a number in a list"))?;
        let name = name.strip_prefix(' ').unwrap_or(name);
        if names.insert(number, encoding.encode(name)?).is_some() {
            return Err(Error::Invalid("number that occurs twice in a list"));
        }
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_for_files() {
        for (name, expected) in [
            ("Waterloo Waterpark", "Waterloo Waterpark"),
            ("始まり", "始まり"),
            ("What?/Why: \"a|b\"", "What--Why- -a-b-"),
            ("...And Then. ", "And Then"),
            ("a\r\n\0b", "ab"),
            ("..", "x"),
            ("con", "_con"),
            ("Com1.old", "_Com1.old"),
            ("Common", "Common"),
        ] {
            assert_eq!(sanitize(name, "x"), expected);
        }
    }

    #[test]
    fn cut_characters_are_removed() {
        let encoding = TextEncoding::ShiftJis;
        for (name, expected) in [
            (&b"a\x93\xfa"[..], &b"a\x93\xfa"[..]),
            (b"a\x93\xfa\x93", b"a\x93\xfa"),
            (b"a\xff\x93\xfa", b"a\xff\x93\xfa"),
            (b"", b""),
        ] {
            assert_eq!(without_cut_character(name, encoding), expected);
        }
    }

    #[test]
    fn numbers_are_split_off() {
        assert_eq!(leading_number("00128.txt"), Some((128, ".txt")));
        assert_eq!(leading_number("-0012.bin"), Some((-12, ".bin")));
        assert_eq!(leading_number("07 7th Level"), Some((7, " 7th Level")));
        assert_eq!(leading_number("99999.txt"), None);
        assert_eq!(leading_number("a1"), None);
        assert_eq!(leading_number("-"), None);
    }

    #[test]
    fn lists_are_read() {
        let names = parse_list("00128 Title\r\n\r\n3  a\n", TextEncoding::ShiftJis).unwrap();
        assert_eq!(names[&128], b"Title");
        assert_eq!(names[&3], b" a");
        assert!(parse_list("Title", TextEncoding::ShiftJis).is_err());
        assert!(parse_list("1 a\n01 b", TextEncoding::ShiftJis).is_err());
    }
}
