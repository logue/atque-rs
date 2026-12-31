//! Terminals: the `term` chunk of a level and its text form.
//!
//! The text form is the `.term.txt` format of Atque, in UTF-8. It leaves out a
//! few values that the games ignore or recalculate, so [`update`] keeps the
//! original bytes of every terminal whose text has not changed.

mod colors;
mod layout;
mod preview;
pub(crate) mod text;

pub use colors::{MARATHON_COLORS, RUBICON_COLORS, Rgb, override_colors};
pub use preview::{
    GroupKind, GroupLayout, Placement, TerminalLayout, TextRun, group_lines, layout,
};

use crate::bytes::array;
use crate::encoding::TextEncoding;
use crate::{Error, Result};

const HEADER_SIZE: usize = 10;
const GROUP_SIZE: usize = 12;
const CHANGE_SIZE: usize = 6;

/// Header flag: the text is encoded.
const ENCODED: u16 = 0x0001;
/// Number of lines that fit on a screen of the game.
const LINES_PER_PAGE: i16 = 22;

/// The text form of the terminals of a level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalText {
    /// Content of the `.term.txt` file.
    pub text: String,
    /// Numbers of the terminals that the text does not describe completely.
    /// Editing one of them loses something, such as a style that the text form
    /// has no code for.
    pub incomplete: Vec<usize>,
}

/// Converts a `term` chunk to text.
///
/// # Arguments
///
/// * `chunk` - Data of the chunk.
/// * `encoding` - Encoding of the text in the chunk.
///
/// # Errors
///
/// Fails if the chunk is damaged, has a group of an unknown type, or has text
/// that is not valid in the encoding. The offset in [`Error::Undecodable`]
/// counts from the start of the text of the terminal.
pub fn to_text(chunk: &[u8], encoding: TextEncoding) -> Result<TerminalText> {
    let mut result = TerminalText {
        text: String::new(),
        incomplete: Vec::new(),
    };
    for (number, bytes) in split(chunk)?.into_iter().enumerate() {
        let terminal = Terminal::parse(bytes)?;
        let text = text::write(&terminal, number, encoding)?;
        let complete = text::read(&text, number, encoding)
            .is_ok_and(|copy| copy.len() == 1 && copy[0].meaning() == terminal.meaning());
        if !complete {
            result.incomplete.push(number);
        }
        result.text.push_str(&text);
    }
    Ok(result)
}

/// Converts text to a `term` chunk.
///
/// Any line ends and a byte order mark are accepted.
///
/// # Arguments
///
/// * `text` - Content of a `.term.txt` file.
/// * `encoding` - Encoding of the text in the chunk.
///
/// # Errors
///
/// [`Error::TerminalSyntax`] or [`Error::Unencodable`], which name the line, or
/// [`Error::TooLarge`] for a terminal that exceeds the limits of the format.
///
/// # Examples
///
/// ```
/// use atque::{encoding::TextEncoding, terminal};
///
/// let text = ";\n#TERMINAL 0\n#INFORMATION\n$BHello$b\n#ENDTERMINAL 0\n";
/// let chunk = terminal::from_text(text, TextEncoding::ShiftJis)?;
/// assert_eq!(terminal::to_text(&chunk, TextEncoding::ShiftJis)?.text, text);
/// # Ok::<(), atque::Error>(())
/// ```
pub fn from_text(text: &str, encoding: TextEncoding) -> Result<Vec<u8>> {
    let mut chunk = Vec::new();
    for terminal in text::read(text, 0, encoding)? {
        chunk.extend(terminal.to_bytes()?);
    }
    Ok(chunk)
}

/// Converts edited text to a `term` chunk, and keeps the original bytes of the
/// terminals that have not changed.
///
/// # Arguments
///
/// * `original` - The chunk that the text was made from.
/// * `text` - Content of the edited `.term.txt` file.
/// * `encoding` - Encoding of the text in the chunk.
///
/// # Errors
///
/// The same as for [`from_text`], and those of a damaged original.
pub fn update(original: &[u8], text: &str, encoding: TextEncoding) -> Result<Vec<u8>> {
    let originals = split(original)?;
    let mut chunk = Vec::new();
    for (number, terminal) in text::read(text, 0, encoding)?.into_iter().enumerate() {
        // Compares with what the text of the original gives, not with the
        // original itself, which may have more than the text can describe.
        let unchanged = originals.get(number).filter(|bytes| {
            Terminal::parse(bytes)
                .and_then(|original| text::write(&original, number, encoding))
                .and_then(|text| text::read(&text, number, encoding))
                .is_ok_and(|copy| copy == [terminal.clone()])
        });
        match unchanged {
            Some(bytes) => chunk.extend(*bytes),
            None => chunk.extend(terminal.to_bytes()?),
        }
    }
    Ok(chunk)
}

/// Finds everything that keeps [`from_text`] from working.
///
/// # Arguments
///
/// * `text` - Content of a `.term.txt` file, after [`text::normalize`].
/// * `encoding` - Encoding of the text in the chunk.
///
/// # Returns
///
/// The mistakes with their lines.
pub(crate) fn mistakes(text: &str, encoding: TextEncoding) -> Vec<(usize, Error)> {
    let mut scan = text::scan(text, 0, encoding);
    for (line, terminal) in scan.terminals {
        scan.mistakes
            .extend(terminal.to_bytes().err().map(|error| (line, error)));
    }
    scan.mistakes
}

/// Returns the decoded text of each terminal in a `term` chunk, in the encoding
/// of the game.
pub(crate) fn raw_texts(chunk: &[u8]) -> Result<Vec<Vec<u8>>> {
    split(chunk)?
        .into_iter()
        .map(|terminal| Ok(Terminal::parse(terminal)?.text))
        .collect()
}

/// Returns the numbers of the pictures that terminals show next to text.
///
/// # Arguments
///
/// * `chunk` - Data of the `term` chunk. Damaged terminals are skipped.
pub(crate) fn pictures_beside_text(chunk: &[u8]) -> Vec<i16> {
    split(chunk)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|bytes| Terminal::parse(bytes).ok())
        .flat_map(|terminal| terminal.groups)
        .filter(|group| group.kind == text::PICTURE && group.flags & text::CENTER == 0)
        .map(|group| group.argument)
        .collect()
}

/// Splits a chunk into the bytes of its terminals.
fn split(chunk: &[u8]) -> Result<Vec<&[u8]>> {
    let mut terminals = Vec::new();
    let mut rest = chunk;
    while !rest.is_empty() {
        let size = usize::from(u16::from_be_bytes(array(rest, 0, "terminal")?));
        if size < HEADER_SIZE {
            return Err(Error::Invalid("terminal size"));
        }
        let (terminal, after) = rest
            .split_at_checked(size)
            .ok_or(Error::OutOfBounds("terminal"))?;
        terminals.push(terminal);
        rest = after;
    }
    Ok(terminals)
}

/// One terminal, with its text decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Terminal {
    groups: Vec<Group>,
    changes: Vec<Change>,
    text: Vec<u8>,
}

/// A part of a terminal, such as a picture with its text.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Group {
    flags: i16,
    kind: i16,
    argument: i16,
    start: usize,
    length: usize,
    line_count: i16,
}

/// Style and color of the text from a position on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Change {
    position: usize,
    style: Style,
}

/// Style bits and color of text. The default is what each group starts with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Style {
    face: i16,
    color: i16,
}

/// What a player sees of a group: flags, type, argument, position, length, and
/// the style of each byte of the text.
type GroupMeaning = (i16, i16, Option<i16>, usize, usize, Vec<Style>);

impl Terminal {
    fn parse(bytes: &[u8]) -> Result<Self> {
        let u16_at = |offset| array(bytes, offset, "terminal").map(u16::from_be_bytes);
        let i16_at = |offset| array(bytes, offset, "terminal").map(i16::from_be_bytes);
        let position_at = |offset| {
            usize::try_from(i16_at(offset)?).map_err(|_| Error::OutOfBounds("terminal text"))
        };
        let changes_start = HEADER_SIZE + usize::from(u16_at(6)?) * GROUP_SIZE;
        let text_start = changes_start + usize::from(u16_at(8)?) * CHANGE_SIZE;
        let mut text = bytes
            .get(text_start..)
            .ok_or(Error::OutOfBounds("terminal"))?
            .to_vec();
        if u16_at(2)? & ENCODED != 0 {
            toggle_encoding(&mut text);
        }

        let mut groups = Vec::new();
        for offset in (HEADER_SIZE..changes_start).step_by(GROUP_SIZE) {
            let group = Group {
                flags: i16_at(offset)?,
                kind: i16_at(offset + 2)?,
                argument: i16_at(offset + 4)?,
                start: position_at(offset + 6)?,
                length: position_at(offset + 8)?,
                line_count: i16_at(offset + 10)?,
            };
            if group.start + group.length > text.len() {
                return Err(Error::OutOfBounds("terminal text"));
            }
            groups.push(group);
        }
        let mut changes = Vec::new();
        for offset in (changes_start..text_start).step_by(CHANGE_SIZE) {
            changes.push(Change {
                position: position_at(offset)?,
                style: Style {
                    face: i16_at(offset + 2)?,
                    color: i16_at(offset + 4)?,
                },
            });
        }
        Ok(Self {
            groups,
            changes,
            text,
        })
    }

    fn to_bytes(&self) -> Result<Vec<u8>> {
        const TOO_LARGE: Error = Error::TooLarge("terminal");
        let position = |value: usize| i16::try_from(value).map_err(|_| TOO_LARGE);
        let count = |value: usize| u16::try_from(value).map_err(|_| TOO_LARGE);
        let size = HEADER_SIZE
            + self.groups.len() * GROUP_SIZE
            + self.changes.len() * CHANGE_SIZE
            + self.text.len();

        let mut bytes = Vec::with_capacity(size);
        bytes.extend(count(size)?.to_be_bytes());
        bytes.extend(ENCODED.to_be_bytes());
        bytes.extend(LINES_PER_PAGE.to_be_bytes());
        bytes.extend(count(self.groups.len())?.to_be_bytes());
        bytes.extend(count(self.changes.len())?.to_be_bytes());
        for group in &self.groups {
            for value in [
                group.flags,
                group.kind,
                group.argument,
                position(group.start)?,
                position(group.length)?,
                group.line_count,
            ] {
                bytes.extend(value.to_be_bytes());
            }
        }
        for change in &self.changes {
            for value in [
                position(change.position)?,
                change.style.face,
                change.style.color,
            ] {
                bytes.extend(value.to_be_bytes());
            }
        }
        let mut text = self.text.clone();
        toggle_encoding(&mut text);
        bytes.extend(text);
        Ok(bytes)
    }

    /// Returns the style of each byte in the text of a group.
    fn styles(&self, group: &Group) -> Vec<Style> {
        let mut styles = vec![Style::default(); group.length];
        for change in &self.changes {
            if let Some(offset) = change.position.checked_sub(group.start)
                && let Some(rest) = styles.get_mut(offset..)
            {
                rest.fill(change.style);
            }
        }
        styles
    }

    /// Returns the text of a group without the NUL at its end.
    fn shown_text(&self, group: &Group) -> &[u8] {
        let text = &self.text[group.start..group.start + group.length];
        let end = text.iter().rposition(|&byte| byte != 0);
        &text[..end.map_or(0, |last| last + 1)]
    }

    /// Returns what a player sees, without values that make no difference.
    fn meaning(&self) -> (&[u8], Vec<GroupMeaning>) {
        let groups = self
            .groups
            .iter()
            .map(|group| {
                let argument = text::has_argument(group.kind).then_some(group.argument);
                let mut styles = self.styles(group);
                // The last byte is the NUL, which is not drawn.
                styles.pop();
                (
                    group.flags,
                    group.kind,
                    argument,
                    group.start,
                    group.length,
                    styles,
                )
            })
            .collect();
        (&self.text, groups)
    }
}

/// Encodes or decodes the text of a terminal.
fn toggle_encoding(text: &mut [u8]) {
    let (blocks, rest) = text.as_chunks_mut::<4>();
    for block in blocks {
        block[2] ^= 0xFE;
        block[3] ^= 0xED;
    }
    for byte in rest {
        *byte ^= 0xFE;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TextEncoding::{MacRoman, ShiftJis};

    /// Wraps groups into a file with one terminal.
    fn file(groups: &str) -> String {
        format!(";\n#TERMINAL 0\n{groups}#ENDTERMINAL 0\n")
    }

    fn change(position: usize, face: i16, color: i16) -> Change {
        Change {
            position,
            style: Style { face, color },
        }
    }

    fn information(text: &[u8], changes: Vec<Change>) -> Vec<u8> {
        Terminal {
            groups: vec![Group {
                flags: 0,
                kind: 4,
                argument: -1,
                start: 0,
                length: text.len(),
                line_count: 1,
            }],
            changes,
            text: text.to_vec(),
        }
        .to_bytes()
        .unwrap()
    }

    #[test]
    fn text_survives() {
        let text = file(
            "#LOGON 1600\n接続中\n#UNFINISHED\n#PICT 10007 RIGHT\n\
             $C5$B太字$b, $U$I両方$u\n\n#PICT 1 CENTER\n#PICT -1\n#CHECKPOINT 3\na\tb\n\
             #INTERLEVEL TELEPORT 256\n#END\n",
        ) + ";\n#TERMINAL 1\n#ENDTERMINAL 1\n";
        let chunk = from_text(&text, ShiftJis).unwrap();
        let copy = to_text(&chunk, ShiftJis).unwrap();
        assert_eq!(copy.text, text);
        assert!(copy.incomplete.is_empty());
    }

    #[test]
    fn codes_combine_in_any_order() {
        let text = file("#INFORMATION\n$C1$Bbold$C2Red$b\n");
        let chunk = from_text(&text, ShiftJis).unwrap();
        let layout = layout(&chunk, ShiftJis).unwrap();
        let runs: Vec<_> = layout[0].groups[0].lines[0]
            .iter()
            .map(|run| (run.text.as_str(), run.bold, run.color))
            .collect();
        assert_eq!(runs, [("bold", true, 1), ("Red", true, 2)]);
    }

    #[test]
    fn bytes_match_the_format() {
        let chunk = from_text(&file("#PICT 7 RIGHT\n$BA\n"), MacRoman).unwrap();
        #[rustfmt::skip]
        let expected = [
            0, 31, 0, 1, 0, 22, 0, 1, 0, 1,
            0, 1, 0, 12, 0, 7, 0, 0, 0, 3, 0, 1,
            0, 0, 0, 1, 0, 0,
            b'A' ^ 0xFE, b'\r' ^ 0xFE, 0xFE,
        ];
        assert_eq!(chunk, expected);
    }

    #[test]
    fn text_that_looks_like_a_code_survives() {
        let body = b"a$b $C1 $Cx $$i\r#END\r;note\r#INFOMATION\r#ENDTERMINAL 0\r$\r\0";
        for changes in [
            vec![],
            vec![change(0, 1, 3)],
            vec![change(2, 4, 0)],
            vec![change(2, 0, 0)],
        ] {
            let chunk = information(body, changes);
            let text = to_text(&chunk, ShiftJis).unwrap();
            assert!(text.incomplete.is_empty(), "{}", text.text);
        }
    }

    #[test]
    fn what_the_text_cannot_describe_is_reported_and_kept() {
        let chunks = [
            information(b"shadow\r\0", vec![change(0, 0x10, 0)]),
            information(b"color\r\0", vec![change(0, 0, 9)]),
            information(b"no line end\0", vec![]),
            information(b"line\nfeed\r\0", vec![]),
        ];
        let chunk = chunks.concat();
        let text = to_text(&chunk, ShiftJis).unwrap();
        assert_eq!(text.incomplete, [0, 1, 2, 3]);
        assert_eq!(update(&chunk, &text.text, ShiftJis).unwrap(), chunk);

        let edited = text.text.replace("feed", "FEED");
        let updated = update(&chunk, &edited, ShiftJis).unwrap();
        let kept = chunks[..3].concat();
        assert_eq!(updated[..kept.len()], kept);
        assert!(to_text(&updated, ShiftJis).unwrap().text.contains("FEED"));
    }

    #[test]
    fn changes_by_editors_are_accepted() {
        let text = file("#INFORMATION\na\n\nb\n");
        let chunk = from_text(&text, ShiftJis).unwrap();
        for copy in [
            format!("\u{FEFF}{}", text.replace('\n', "\r\n")),
            text.replace('\n', "\r"),
            text.trim_end().to_owned(),
        ] {
            assert_eq!(from_text(&copy, ShiftJis).unwrap(), chunk);
        }
        assert_eq!(from_text("", ShiftJis).unwrap(), b"");
    }

    #[test]
    fn mistakes_name_the_line() {
        for (text, line) in [
            ("text\n", 1),
            ("#TERMINAL\n", 1),
            (";\n#TERMINAL 1\n#ENDTERMINAL 1\n", 2),
            ("#TERMINAL 0\n#END\n", 1),
            ("#TERMINAL 0\n#TERMINAL 1\n#ENDTERMINAL 1\n", 2),
            (&file("text\n"), 3),
            (&file("#PICT x\n"), 3),
            (&file("#PICT 40000\n"), 3),
            (&file("#PICT 1 MIDDLE\n"), 3),
            (&file("#PICT 1 CENTER\n\ntext\n"), 5),
            (&file("#END\na\0b\n"), 4),
        ] {
            assert!(
                matches!(from_text(text, ShiftJis), Err(Error::TerminalSyntax { line: l, .. }) if l == line),
                "{text:?}: {:?}",
                from_text(text, ShiftJis)
            );
        }
        assert!(matches!(
            from_text(&file("#END\n$B한\n"), ShiftJis),
            Err(Error::Unencodable {
                line: 4,
                column: 3,
                ..
            })
        ));
    }

    #[test]
    fn too_long_text_is_an_error() {
        let text = file(&format!("#INFORMATION\n{}\n", "あ".repeat(17000)));
        assert_eq!(from_text(&text, ShiftJis), Err(Error::TooLarge("terminal")));
    }

    #[test]
    fn damaged_chunks_do_not_panic() {
        let text = file("#PICT 7 RIGHT\n$B太$b字\n#LOGOFF 1\nx\n");
        let chunk = from_text(&text, ShiftJis).unwrap();
        for index in 0..chunk.len() {
            assert!(to_text(&chunk[..index.max(1)], ShiftJis).is_err());
            for value in [0, 1, 0x7F, 0x80, 0xFF] {
                let mut damaged = chunk.clone();
                damaged[index] = value;
                if let Ok(text) = to_text(&damaged, ShiftJis) {
                    let _ = update(&damaged, &text.text, ShiftJis);
                }
            }
        }
    }
}
