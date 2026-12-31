//! What a terminal shows: groups with wrapped lines and styled text.

use super::layout::line_lengths;
use super::{Group, Style, Terminal, split, text};
use crate::encoding::TextEncoding;
use crate::{Error, Result};

/// Type of a [`GroupLayout`]. The names are those of the `.term.txt` format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    /// Start of the connection. The argument is a picture.
    Logon,
    /// The following groups are shown before the mission is finished.
    Unfinished,
    /// The following groups are shown after the mission is finished.
    Finished,
    /// The following groups are shown after the mission has failed.
    Failed,
    /// Text over the whole width.
    Information,
    /// End of the groups for a state of the mission.
    End,
    /// Teleports to the level in the argument.
    InterlevelTeleport,
    /// Teleports to the polygon in the argument.
    IntralevelTeleport,
    /// Map with the goal in the argument, and text next to it.
    Checkpoint,
    /// Plays the sound in the argument.
    Sound,
    /// Plays the movie in the argument.
    Movie,
    /// Plays the music in the argument.
    Track,
    /// The picture in the argument, and text next to it.
    Picture,
    /// End of the connection. The argument is a picture.
    Logoff,
    /// View of the camera in the argument.
    Camera,
    /// Static noise.
    Static,
    /// Activates the tag in the argument.
    Tag,
}

impl GroupKind {
    /// All types, in the order of their numbers in the file.
    const ALL: [Self; 17] = [
        Self::Logon,
        Self::Unfinished,
        Self::Finished,
        Self::Failed,
        Self::Information,
        Self::End,
        Self::InterlevelTeleport,
        Self::IntralevelTeleport,
        Self::Checkpoint,
        Self::Sound,
        Self::Movie,
        Self::Track,
        Self::Picture,
        Self::Logoff,
        Self::Camera,
        Self::Static,
        Self::Tag,
    ];

    /// Returns the name in the `.term.txt` format, such as `PICT`.
    pub fn name(self) -> &'static str {
        text::name(self as usize)
    }
}

/// Place of the picture or map of a [`GroupLayout`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// On the left, with the text on the right.
    Left,
    /// On the right, with the text on the left.
    Right,
    /// In the center, without text.
    Center,
}

/// Characters of a line that look the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRun {
    /// The characters, without style codes and line ends.
    pub text: String,
    /// Whether the text is bold.
    pub bold: bool,
    /// Whether the text is italic.
    pub italic: bool,
    /// Whether the text is underlined.
    pub underline: bool,
    /// Number of the color, from 0 to 7 in valid files.
    pub color: i16,
}

/// A group of a [`TerminalLayout`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupLayout {
    /// Type of the group.
    pub kind: GroupKind,
    /// Number that the type needs, such as that of a picture.
    pub argument: Option<i16>,
    /// Place of the picture or map, if the type has one.
    pub placement: Placement,
    /// Lines as the game wraps them. Empty lines have no runs.
    pub lines: Vec<Vec<TextRun>>,
}

/// What a terminal shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalLayout {
    /// The groups in the order of the file.
    pub groups: Vec<GroupLayout>,
}

/// Returns what the terminals in a `term` chunk show.
///
/// Lines break where Aleph One breaks them with its usual fonts: Source Han Mono
/// in Aleph One JP, and Courier Prime for scenarios in Mac OS Roman. Draw them
/// without wrapping them again.
///
/// # Arguments
///
/// * `chunk` - Data of the chunk. Use [`from_text`](super::from_text) for text
///   that is being edited.
/// * `encoding` - Encoding of the text in the chunk.
///
/// # Errors
///
/// The same as for [`to_text`](super::to_text).
///
/// # Examples
///
/// ```
/// use atque::encoding::TextEncoding;
/// use atque::terminal::{self, GroupKind};
///
/// let text = "#TERMINAL 0\n#PICT 7 RIGHT\nHello, $C2world\n#ENDTERMINAL 0\n";
/// let chunk = terminal::from_text(text, TextEncoding::ShiftJis)?;
/// let terminals = terminal::layout(&chunk, TextEncoding::ShiftJis)?;
/// let group = &terminals[0].groups[0];
/// assert_eq!((group.kind, group.argument), (GroupKind::Picture, Some(7)));
/// assert_eq!(group.lines[0][1].text, "world");
/// assert_eq!(group.lines[0][1].color, 2);
/// # Ok::<(), atque::Error>(())
/// ```
pub fn layout(chunk: &[u8], encoding: TextEncoding) -> Result<Vec<TerminalLayout>> {
    split(chunk)?
        .into_iter()
        .map(|bytes| {
            let terminal = Terminal::parse(bytes)?;
            let groups = terminal.groups.iter();
            Ok(TerminalLayout {
                groups: groups
                    .map(|group| group_layout(&terminal, group, encoding))
                    .collect::<Result<_>>()?,
            })
        })
        .collect()
}

/// Returns where the groups of a text start, so that an editor can tell which
/// one the cursor is in.
///
/// # Arguments
///
/// * `text` - Content of a `.term.txt` file.
///
/// # Returns
///
/// The lines, counted from 1, of the groups of each terminal. The first group
/// starts in the line of its terminal. If the text has no mistakes, they match
/// the groups of [`layout`].
///
/// # Examples
///
/// ```
/// let text = ";\n#TERMINAL 0\n#LOGON 1\nHello\n#INFORMATION\n#ENDTERMINAL 0\n";
/// assert_eq!(atque::terminal::group_lines(text), [[2, 5]]);
/// ```
pub fn group_lines(text: &str) -> Vec<Vec<usize>> {
    let mut terminals: Vec<Vec<usize>> = Vec::new();
    let mut start = 0;
    for (line, number) in text::normalize(text).lines().zip(1..) {
        match text::directive(line) {
            Some(text::Directive::Terminal(_)) => {
                terminals.push(Vec::new());
                start = number;
            }
            Some(text::Directive::Group(..)) => {
                if let Some(groups) = terminals.last_mut() {
                    groups.push(if groups.is_empty() { start } else { number });
                }
            }
            _ => {}
        }
    }
    terminals
}

fn group_layout(terminal: &Terminal, group: &Group, encoding: TextEncoding) -> Result<GroupLayout> {
    let kind = usize::try_from(group.kind)
        .ok()
        .and_then(|kind| GroupKind::ALL.get(kind))
        .ok_or(Error::Invalid("terminal group type"))?;
    let text = terminal.shown_text(group);
    let styles = terminal.styles(group);
    let mut lines = Vec::new();
    let mut start = 0;
    for length in line_lengths(group, text, encoding) {
        let line = text[start..start + length].strip_suffix(b"\r");
        let line = line.unwrap_or(&text[start..start + length]);
        let runs = runs(line, &styles[start..], encoding);
        lines.push(runs.map_err(|error| match error {
            Error::Undecodable { encoding, offset } => Error::Undecodable {
                encoding,
                offset: group.start + start + offset,
            },
            other => other,
        })?);
        start += length;
    }
    Ok(GroupLayout {
        kind: *kind,
        argument: text::has_argument(group.kind).then_some(group.argument),
        placement: if group.flags & text::RIGHT != 0 {
            Placement::Right
        } else if group.flags & text::CENTER != 0 {
            Placement::Center
        } else {
            Placement::Left
        },
        lines,
    })
}

/// Splits a line where its style changes.
///
/// # Arguments
///
/// * `line` - The line without its end.
/// * `styles` - Style of each byte. That of the first byte applies to a whole
///   character.
/// * `encoding` - Encoding of the line.
fn runs(line: &[u8], styles: &[Style], encoding: TextEncoding) -> Result<Vec<TextRun>> {
    let mut runs = Vec::new();
    let mut start = 0;
    while start < line.len() {
        let style = styles[start];
        let mut end = start;
        while end < line.len() && styles[end] == style {
            end = line.len().min(end + encoding.character_length(line[end]));
        }
        let text = encoding.decode(&line[start..end]);
        runs.push(TextRun {
            text: text.map_err(|error| match error {
                Error::Undecodable { encoding, offset } => Error::Undecodable {
                    encoding,
                    offset: start + offset,
                },
                other => other,
            })?,
            bold: style.face & 1 != 0,
            italic: style.face & 2 != 0,
            underline: style.face & 4 != 0,
            color: style.color,
        });
        start = end;
    }
    Ok(runs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::from_text;
    use TextEncoding::{MacRoman, ShiftJis};

    fn groups(body: &str, encoding: TextEncoding) -> Vec<GroupLayout> {
        let text = format!("#TERMINAL 0\n{body}#ENDTERMINAL 0\n");
        let chunk = from_text(&text, encoding).unwrap();
        layout(&chunk, encoding).unwrap().remove(0).groups
    }

    /// Returns the text of each line.
    fn lines(group: &GroupLayout) -> Vec<String> {
        let text = |line: &Vec<TextRun>| line.iter().map(|run| run.text.as_str()).collect();
        group.lines.iter().map(text).collect()
    }

    #[test]
    fn groups_have_their_types_and_places() {
        let groups = groups(
            "#LOGON 1600\n接続中\n#UNFINISHED\n#PICT 1\n#PICT 2 RIGHT\n#PICT 3 CENTER\n\
             #INTERLEVEL TELEPORT 256\n#TAG 5\n",
            ShiftJis,
        );
        let found: Vec<_> = groups
            .iter()
            .map(|group| (group.kind, group.argument, group.placement))
            .collect();
        assert_eq!(
            found,
            [
                (GroupKind::Logon, Some(1600), Placement::Left),
                (GroupKind::Unfinished, None, Placement::Left),
                (GroupKind::Picture, Some(1), Placement::Left),
                (GroupKind::Picture, Some(2), Placement::Right),
                (GroupKind::Picture, Some(3), Placement::Center),
                (GroupKind::InterlevelTeleport, Some(256), Placement::Left),
                (GroupKind::Tag, Some(5), Placement::Left),
            ]
        );
        assert_eq!(lines(&groups[0]), ["接続中"]);
        assert_eq!(groups[2].kind.name(), "PICT");
        assert_eq!(groups[5].kind.name(), "INTERLEVEL TELEPORT");
    }

    #[test]
    fn styles_continue_on_the_next_line() {
        let groups = groups("#INFORMATION\n普通$B$C3太\n\n字$b$I斜$U\n", ShiftJis);
        let run = |text: &str, bold, italic, color| TextRun {
            text: text.to_owned(),
            bold,
            italic,
            underline: false,
            color,
        };
        assert_eq!(
            groups[0].lines,
            [
                vec![run("普通", false, false, 0), run("太", true, false, 3)],
                vec![],
                vec![run("字", true, false, 3), run("斜", false, true, 3)],
            ]
        );
    }

    #[test]
    fn text_next_to_pictures_is_narrower() {
        let text = "a".repeat(50);
        let groups = groups(
            &format!(
                "#INFORMATION\n{text}\n#PICT 1\n{text}\n#CHECKPOINT 1\n{text}\n#LOGOFF 1\n{text}\n"
            ),
            MacRoman,
        );
        let half = vec!["a".repeat(44), "a".repeat(6)];
        assert_eq!(lines(&groups[0]), [text.as_str()]);
        assert_eq!(lines(&groups[1]), half);
        assert_eq!(lines(&groups[2]), half);
        assert_eq!(lines(&groups[3]), [text]);
    }

    #[test]
    fn a_change_inside_a_character_does_not_split_it() {
        let style = |face| Style { face, color: 0 };
        let text = ShiftJis.encode("あい").unwrap();
        let styles = [style(0), style(1), style(1), style(1)];
        let runs = runs(&text, &styles, ShiftJis).unwrap();
        assert_eq!((runs[0].text.as_str(), runs[0].bold), ("あ", false));
        assert_eq!((runs[1].text.as_str(), runs[1].bold), ("い", true));
    }

    #[test]
    fn invalid_text_is_reported_with_its_place() {
        let text = "#TERMINAL 0\n#LOGON 1\nab\n#INFORMATION\nc\nd\u{E9}\n#ENDTERMINAL 0\n";
        let chunk = from_text(text, MacRoman).unwrap();
        // "ab\r\0c\rd" comes before the character, which is 0x8E.
        let error = layout(&chunk, TextEncoding::Utf8).unwrap_err();
        assert!(matches!(error, Error::Undecodable { offset: 7, .. }));
    }
}
