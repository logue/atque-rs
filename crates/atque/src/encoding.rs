//! Text encodings of scenario files.
//!
//! Split text files are always UTF-8. The text inside a scenario stays in the
//! encoding of the game: Shift_JIS in Japanese scenarios, Mac OS Roman in the
//! others. Text that cannot be converted is an error, never replaced silently.

use std::fmt;

use encoding_rs::{Encoder, EncoderResult, MACINTOSH, SHIFT_JIS};

use crate::{Error, Result};

/// An encoding of the text inside a scenario.
///
/// Everything that depends on the encoding is a method in this file, with a
/// `match` that has to be extended for a new one, such as Big5. An encoding fits
/// if ASCII stays the same and no other character has a byte below 0x40, because
/// the codes in terminals are found without decoding the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TextEncoding {
    /// Shift_JIS as used by Windows, with the NEC and IBM characters.
    ShiftJis,
    /// Mac OS Roman. Every byte is valid, so it cannot be detected.
    MacRoman,
    /// UTF-8, which the games do not support yet.
    Utf8,
}

impl TextEncoding {
    /// Guesses whether the texts of a scenario are UTF-8 or Shift_JIS.
    ///
    /// Pass all texts together: a short Shift_JIS text can happen to be valid
    /// UTF-8 as well. Mac OS Roman is never detected.
    ///
    /// # Arguments
    ///
    /// * `texts` - All texts of the scenario, as stored.
    ///
    /// # Returns
    ///
    /// [`Utf8`](Self::Utf8) if the texts have non-ASCII characters and are all
    /// valid UTF-8, otherwise [`ShiftJis`](Self::ShiftJis).
    pub fn detect<'a>(texts: impl IntoIterator<Item = &'a [u8]>) -> Self {
        let mut ascii = true;
        for text in texts {
            if std::str::from_utf8(text).is_err() {
                return Self::ShiftJis;
            }
            ascii &= text.is_ascii();
        }
        if ascii { Self::ShiftJis } else { Self::Utf8 }
    }

    /// Reads a comment such as `<!-- Encode: Shift_JIS -->` in MML, which tells
    /// the encoding of a whole scenario. The games ignore it.
    ///
    /// # Returns
    ///
    /// `None` without such a comment, or the name as an error if the encoding is
    /// unknown.
    pub(crate) fn declared(mml: &[u8]) -> Option<std::result::Result<Self, String>> {
        // The comment is ASCII; what is around it may be in any encoding.
        let mml = String::from_utf8_lossy(mml);
        let name = mml.split("<!--").skip(1).find_map(|comment| {
            let (key, name) = comment.split_once("-->")?.0.split_once(':')?;
            let key = key.trim();
            (key.eq_ignore_ascii_case("encode") || key.eq_ignore_ascii_case("encoding"))
                .then(|| name.trim())
        })?;
        let plain: String = name
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|character| character.to_ascii_lowercase())
            .collect();
        Some(match plain.as_str() {
            "shiftjis" | "sjis" | "macjapanese" => Ok(Self::ShiftJis),
            "macroman" | "macosroman" | "macintosh" => Ok(Self::MacRoman),
            "utf8" => Ok(Self::Utf8),
            _ => Err(name.to_owned()),
        })
    }

    /// Converts text from a scenario to a string.
    ///
    /// # Errors
    ///
    /// [`Error::Undecodable`] with the position of the first invalid byte.
    ///
    /// # Examples
    ///
    /// ```
    /// use atque::encoding::TextEncoding;
    ///
    /// let text = TextEncoding::ShiftJis.decode(b"\x93\xfa\x96\x7b")?;
    /// assert_eq!(text, "日本");
    /// # Ok::<(), atque::Error>(())
    /// ```
    pub fn decode(self, bytes: &[u8]) -> Result<String> {
        let encoding = match self {
            Self::ShiftJis => SHIFT_JIS,
            Self::MacRoman => MACINTOSH,
            Self::Utf8 => {
                return match std::str::from_utf8(bytes) {
                    Ok(text) => Ok(text.to_owned()),
                    Err(error) => Err(self.undecodable(error.valid_up_to())),
                };
            }
        };
        if let Some(text) = encoding.decode_without_bom_handling_and_without_replacement(bytes) {
            return Ok(text.into_owned());
        }
        // Characters are at most two bytes long, so the longest valid start of
        // the text ends where the first invalid character begins.
        let mut offset = 0;
        while offset < bytes.len() {
            let valid = (1..=2).find(|&length| {
                bytes.get(offset..offset + length).is_some_and(|character| {
                    encoding
                        .decode_without_bom_handling_and_without_replacement(character)
                        .is_some()
                })
            });
            match valid {
                Some(length) => offset += length,
                None => break,
            }
        }
        Err(self.undecodable(offset))
    }

    /// Converts a string to the bytes stored in a scenario.
    ///
    /// For Shift_JIS, a few characters that have two common Unicode mappings
    /// are accepted in both forms, such as the wave dash that macOS types.
    ///
    /// # Errors
    ///
    /// [`Error::Unencodable`] with the first character that the encoding does
    /// not have, and its line and column.
    ///
    /// # Examples
    ///
    /// ```
    /// use atque::encoding::TextEncoding;
    ///
    /// assert_eq!(TextEncoding::ShiftJis.encode("日本")?, b"\x93\xfa\x96\x7b");
    /// assert!(TextEncoding::ShiftJis.encode("한국").is_err());
    /// # Ok::<(), atque::Error>(())
    /// ```
    pub fn encode(self, text: &str) -> Result<Vec<u8>> {
        let mut encoder = match self {
            Self::ShiftJis => SHIFT_JIS.new_encoder(),
            Self::MacRoman => MACINTOSH.new_encoder(),
            Self::Utf8 => return Ok(text.as_bytes().to_vec()),
        };
        let mut bytes = Vec::new();
        let mut rest = text;
        while let Some((character, after)) = encode_until_unmappable(&mut encoder, rest, &mut bytes)
        {
            let replacement = match self {
                Self::ShiftJis => same_character(character),
                Self::MacRoman | Self::Utf8 => None,
            };
            let Some(replacement) = replacement else {
                let before = &text[..text.len() - after.len() - character.len_utf8()];
                return Err(self.unencodable(character, before));
            };
            let mut buffer = [0; 4];
            encode_until_unmappable(
                &mut encoder,
                replacement.encode_utf8(&mut buffer),
                &mut bytes,
            );
            rest = after;
        }
        Ok(bytes)
    }

    /// Returns the length in bytes of the character that starts with a byte.
    pub(crate) fn character_length(self, first: u8) -> usize {
        match (self, first) {
            (Self::MacRoman, _) => 1,
            (Self::ShiftJis, 0x81..=0x9F | 0xE0..=0xFC) => 2,
            (Self::ShiftJis, _) => 1,
            (Self::Utf8, 0xC0..=0xDF) => 2,
            (Self::Utf8, 0xE0..=0xEF) => 3,
            (Self::Utf8, 0xF0..=0xFF) => 4,
            (Self::Utf8, _) => 1,
        }
    }

    /// Returns the widths in pixels of a character of one byte and of a longer
    /// one, in the terminal font of the game at 12 points.
    ///
    /// Aleph One JP uses Source Han Mono, where a half-width character is two
    /// thirds as wide as a full-width one, and the English version Courier Prime.
    pub(crate) fn character_widths(self) -> (u32, u32) {
        match self {
            Self::MacRoman => (7, 7),
            Self::ShiftJis | Self::Utf8 => (8, 12),
        }
    }

    /// Returns the Mac OS Roman character that a character has been, if English
    /// text was read in this encoding.
    ///
    /// This only works for bytes that are a character of their own.
    pub(crate) fn western_character(self, character: char) -> Option<char> {
        match self {
            Self::ShiftJis if ('\u{FF61}'..='\u{FF9F}').contains(&character) => {
                let byte = self.encode(character.encode_utf8(&mut [0; 4])).ok()?;
                Self::MacRoman.decode(&byte).ok()?.chars().next()
            }
            Self::ShiftJis | Self::MacRoman | Self::Utf8 => None,
        }
    }

    fn undecodable(self, offset: usize) -> Error {
        Error::Undecodable {
            encoding: self,
            offset,
        }
    }

    fn unencodable(self, character: char, before: &str) -> Error {
        let line_start = before.rfind(['\n', '\r']).map_or(0, |index| index + 1);
        // CR LF, CR and LF each end one line.
        let line_ends = before.replace("\r\n", "\n").matches(['\n', '\r']).count();
        Error::Unencodable {
            encoding: self,
            character,
            line: line_ends + 1,
            column: before[line_start..].chars().count() + 1,
        }
    }
}

impl fmt::Display for TextEncoding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ShiftJis => "Shift_JIS",
            Self::MacRoman => "Mac OS Roman",
            Self::Utf8 => "UTF-8",
        })
    }
}

/// Appends the encoded text to `bytes`, up to the first character that the
/// encoding does not have.
///
/// # Returns
///
/// That character and the text after it, or `None` if everything was encoded.
fn encode_until_unmappable<'a>(
    encoder: &mut Encoder,
    text: &'a str,
    bytes: &mut Vec<u8>,
) -> Option<(char, &'a str)> {
    let mut rest = text;
    loop {
        // Both encodings need at most as many bytes as UTF-8; the rest is slack.
        bytes.reserve(rest.len() + 16);
        let (result, read) = encoder.encode_from_utf8_to_vec_without_replacement(rest, bytes, true);
        rest = &rest[read..];
        match result {
            EncoderResult::InputEmpty => return None,
            EncoderResult::OutputFull => {}
            EncoderResult::Unmappable(character) => return Some((character, rest)),
        }
    }
}

/// Returns the Windows form of a JIS character that other systems, such as
/// macOS, map to a different Unicode character.
fn same_character(character: char) -> Option<char> {
    Some(match character {
        '\u{301C}' => '\u{FF5E}', // wave dash
        '\u{2016}' => '\u{2225}', // double vertical line
        '\u{2014}' => '\u{2015}', // em dash
        '\u{00A2}' => '\u{FFE0}', // cent sign
        '\u{00A3}' => '\u{FFE1}', // pound sign
        '\u{00AC}' => '\u{FFE2}', // not sign
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use TextEncoding::{MacRoman, ShiftJis, Utf8};

    #[test]
    fn codes_in_terminals_can_be_found_without_decoding() {
        for encoding in [ShiftJis, MacRoman, Utf8] {
            for character in '\0'..='\u{FFFF}' {
                let Ok(bytes) = encoding.encode(character.encode_utf8(&mut [0; 4])) else {
                    continue;
                };
                if character.is_ascii() {
                    assert_eq!(bytes, [character as u8]);
                } else {
                    assert!(bytes.iter().all(|&byte| byte >= 0x40), "{character}");
                    assert_eq!(encoding.character_length(bytes[0]), bytes.len());
                }
            }
        }
    }

    #[test]
    fn comments_tell_the_encoding() {
        for (mml, expected) in [
            ("<marathon/>", None),
            (
                "<!-- a: b --><!-- Encode: Shift_JIS -->",
                Some(Ok(ShiftJis)),
            ),
            ("<a><!--ENCODING:utf-8--></a>", Some(Ok(Utf8))),
            ("<!-- encode : Mac OS Roman -->", Some(Ok(MacRoman))),
            ("<!-- Encode: Big5 -->", Some(Err("Big5".to_owned()))),
            ("<!-- Encode: Shift_JIS", None),
            ("Encode: Shift_JIS", None),
        ] {
            assert_eq!(TextEncoding::declared(mml.as_bytes()), expected, "{mml}");
        }
        assert_eq!(
            TextEncoding::declared(b"\x93\xfa<!-- Encode: SJIS -->"),
            Some(Ok(ShiftJis))
        );
    }

    #[test]
    fn garbled_text_of_rubicon_x_survives() {
        let text = "㍻㌘㍊㍑㍼卲ｱ表ソ";
        let bytes = ShiftJis.encode(text).unwrap();
        assert_eq!(ShiftJis.decode(&bytes).unwrap(), text);
    }

    #[test]
    fn every_mac_roman_byte_survives() {
        let bytes: Vec<u8> = (0..=255).collect();
        let text = MacRoman.decode(&bytes).unwrap();
        assert_eq!(MacRoman.encode(&text).unwrap(), bytes);
    }

    #[test]
    fn both_unicode_forms_become_the_same_bytes() {
        for (mac, windows) in [
            ("〜", "～"),
            ("‖", "∥"),
            ("—", "―"),
            ("¢", "￠"),
            ("£", "￡"),
            ("¬", "￢"),
            ("−", "－"),
        ] {
            let text = format!("あ{mac}い");
            assert_eq!(
                ShiftJis.encode(&text).unwrap(),
                ShiftJis.encode(&format!("あ{windows}い")).unwrap(),
                "{mac}"
            );
        }
    }

    #[test]
    fn missing_characters_are_reported_with_their_position() {
        for text in [
            "一行目\nあ〜い한",
            "一行目\r\nあ〜い한",
            "一行目\rあ〜い한글",
        ] {
            assert_eq!(
                ShiftJis.encode(text),
                Err(Error::Unencodable {
                    encoding: ShiftJis,
                    character: '한',
                    line: 2,
                    column: 4,
                })
            );
        }
        assert!(MacRoman.encode("〜").is_err());
    }

    #[test]
    fn invalid_bytes_are_reported_with_their_position() {
        for bytes in [
            &b"a\x93\xfa\xff b"[..],
            b"a\x93\xfa\x93",
            b"a\x93\xfa\x93\x20",
        ] {
            assert_eq!(
                ShiftJis.decode(bytes),
                Err(Error::Undecodable {
                    encoding: ShiftJis,
                    offset: 3,
                })
            );
        }
        assert!(matches!(
            Utf8.decode(b"ab\xff"),
            Err(Error::Undecodable { offset: 2, .. })
        ));
    }

    #[test]
    fn detection_considers_all_texts() {
        let kana = ShiftJis.encode("ﾃｽ").unwrap();
        assert!(std::str::from_utf8(&kana).is_ok());
        let japanese = ShiftJis.encode("日本").unwrap();
        assert_eq!(TextEncoding::detect([&kana[..], &japanese]), ShiftJis);
        assert_eq!(TextEncoding::detect(["日本".as_bytes(), b"abc"]), Utf8);
        assert_eq!(TextEncoding::detect([&b"abc"[..]]), ShiftJis);
    }
}
