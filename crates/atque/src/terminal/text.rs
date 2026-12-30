//! Reads and writes the `.term.txt` format.

use super::layout::line_count;
use super::{Change, Group, Style, Terminal};
use crate::encoding::TextEncoding;
use crate::{Error, Result};

/// Group flag: the picture is on the right.
const RIGHT: i16 = 0x0001;
/// Group flag: the picture is in the center, without text.
pub(super) const CENTER: i16 = 0x0002;

/// Type of the groups with a picture and text.
const PICTURE: i16 = 12;

/// Name of each group type, and whether an argument follows it.
const GROUPS: [(&str, bool); 17] = [
    ("LOGON", true),
    ("UNFINISHED", false),
    ("FINISHED", false),
    ("FAILED", false),
    ("INFORMATION", false),
    ("END", false),
    ("INTERLEVEL TELEPORT", true),
    ("INTRALEVEL TELEPORT", true),
    ("CHECKPOINT", true),
    ("SOUND", true),
    ("MOVIE", true),
    ("TRACK", true),
    ("PICT", true),
    ("LOGOFF", true),
    ("CAMERA", true),
    ("STATIC", true),
    ("TAG", true),
];

/// Codes that turn a style bit on and off.
const FACES: [(i16, char, char); 3] = [(1, 'B', 'b'), (2, 'I', 'i'), (4, 'U', 'u')];

/// A line that starts with `#` and a known name.
enum Directive<'a> {
    Terminal(&'a str),
    EndTerminal,
    Group(i16, &'a str),
}

/// Returns whether the argument of a group type is written.
pub(super) fn has_argument(kind: i16) -> bool {
    usize::try_from(kind).is_ok_and(|kind| GROUPS.get(kind).is_some_and(|group| group.1))
}

/// Recognizes a directive. Other lines that start with `#` are plain text.
fn directive(line: &str) -> Option<Directive<'_>> {
    let line = line.strip_prefix('#')?;
    let after = |name: &str| {
        line.strip_prefix(name)
            .filter(|rest| rest.is_empty() || rest.starts_with([' ', '\t']))
    };
    if let Some(rest) = after("TERMINAL") {
        return Some(Directive::Terminal(rest));
    }
    if after("ENDTERMINAL").is_some() {
        return Some(Directive::EndTerminal);
    }
    (0..)
        .zip(GROUPS)
        .find_map(|(kind, (name, _))| Some(Directive::Group(kind, after(name)?)))
}

/// Writes a terminal as text.
///
/// # Errors
///
/// Fails for a group of an unknown type and for text that is not valid in the
/// encoding.
pub(super) fn write(terminal: &Terminal, number: usize, encoding: TextEncoding) -> Result<String> {
    let mut out = format!(";\n#TERMINAL {number}\n");
    for group in &terminal.groups {
        let (name, has_argument) = usize::try_from(group.kind)
            .ok()
            .and_then(|kind| GROUPS.get(kind))
            .ok_or(Error::Invalid("terminal group type"))?;
        out.push('#');
        out.push_str(name);
        if *has_argument {
            out.push_str(&format!(" {}", group.argument));
        }
        if group.kind == PICTURE {
            if group.flags & RIGHT != 0 {
                out.push_str(" RIGHT");
            } else if group.flags & CENTER != 0 {
                out.push_str(" CENTER");
            }
        }
        out.push('\n');
        write_body(terminal, group, encoding, &mut out)?;
    }
    out.push_str(&format!("#ENDTERMINAL {number}\n"));
    Ok(out)
}

/// Writes the text of a group with its style codes.
fn write_body(
    terminal: &Terminal,
    group: &Group,
    encoding: TextEncoding,
    out: &mut String,
) -> Result<()> {
    let mut end = group.start + group.length;
    while end > group.start && terminal.text[end - 1] == 0 {
        end -= 1;
    }
    let mut changes = terminal
        .changes
        .iter()
        .filter(|change| (group.start..end).contains(&change.position))
        .peekable();
    let mut style = Style::default();
    let mut line_style = style;
    let mut line = String::new();
    let mut position = group.start;
    while position < end {
        while let Some(change) = changes.next_if(|change| change.position <= position) {
            let length = line.len();
            write_codes(style, change.style, &mut line);
            if line.len() == length && line.ends_with('$') {
                // A change without effect splits what looks like a code.
                line.push_str(&same_style(change.style));
            }
            style = change.style;
        }
        if terminal.text[position] == b'\r' {
            finish_line(&line, line_style, out);
            line.clear();
            line_style = style;
            position += 1;
            continue;
        }
        let limit = changes
            .peek()
            .map_or(end, |change| change.position.min(end));
        let length = terminal.text[position..limit]
            .iter()
            .position(|&byte| byte == b'\r')
            .unwrap_or(limit - position);
        let part = encoding
            .decode(&terminal.text[position..position + length])
            .map_err(|error| match error {
                Error::Undecodable { encoding, offset } => Error::Undecodable {
                    encoding,
                    offset: position + offset,
                },
                other => other,
            })?;
        write_plain(&part, style, &mut line);
        position += length;
    }
    if !line.is_empty() {
        finish_line(&line, line_style, out);
    }
    Ok(())
}

/// Appends the codes that lead from one style to another.
fn write_codes(from: Style, to: Style, line: &mut String) {
    if from.color != to.color && (0..=7).contains(&to.color) {
        line.push_str(&format!("$C{}", to.color));
    }
    for (bit, on, off) in FACES {
        if (from.face ^ to.face) & bit != 0 {
            line.push('$');
            line.push(if to.face & bit != 0 { on } else { off });
        }
    }
}

/// Appends text and keeps a `$` in it from being read as a code.
fn write_plain(text: &str, style: Style, line: &mut String) {
    for (index, character) in text.char_indices() {
        line.push(character);
        if character == '$' && code(&text[index..]).is_some() {
            line.push_str(&same_style(style));
        }
    }
}

/// Appends a line to the output and keeps it from being read as a directive or
/// a comment.
fn finish_line(line: &str, style: Style, out: &mut String) {
    if line.starts_with(';') || directive(line).is_some() {
        out.push_str(&same_style(style));
    }
    out.push_str(line);
    out.push('\n');
}

/// Returns a code without effect. It separates characters that would have a
/// special meaning together, in a way that the original Atque understands too.
fn same_style(style: Style) -> String {
    format!("$C{}", style.color.clamp(0, 7))
}

/// Reads a code at the start of the text.
///
/// # Returns
///
/// The length of the code and what it does to a style.
fn code(text: &str) -> Option<(usize, impl Fn(&mut Style) + use<>)> {
    let mut characters = text.strip_prefix('$')?.chars();
    let name = characters.next()?;
    let (length, bit, value) = if name == 'C' {
        let color = characters.next()?.to_digit(8)?;
        (3, None, color as i16)
    } else {
        FACES.iter().find_map(|&(bit, on, off)| {
            (name == on || name == off).then_some((2, Some(bit), i16::from(name == on)))
        })?
    };
    Some((length, move |style: &mut Style| match bit {
        None => style.color = value,
        Some(bit) => style.face = (style.face & !bit) | (bit * value),
    }))
}

/// Reads all terminals of a file.
///
/// # Arguments
///
/// * `text` - Content of the file.
/// * `first` - Number of the first terminal.
/// * `encoding` - Encoding of the text in the terminals.
///
/// # Errors
///
/// [`Error::TerminalSyntax`] or [`Error::Unencodable`], which name the line.
pub(super) fn read(text: &str, first: usize, encoding: TextEncoding) -> Result<Vec<Terminal>> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    // Checks the text as a whole, so that errors have its line and column.
    encoding.encode(&text)?;

    let mut terminals = Vec::new();
    // The terminal that is being read, and the line where it starts.
    let mut open: Option<(Builder, usize)> = None;
    for (line, number) in text.lines().zip(1..) {
        let error = |reason| {
            Err(Error::TerminalSyntax {
                line: number,
                reason,
            })
        };
        if line.starts_with(';') {
            continue;
        }
        if line.contains('\0') {
            return error("the line has a NUL character");
        }
        match (directive(line), &mut open) {
            (Some(Directive::Terminal(rest)), None) => {
                match rest.trim().parse::<usize>() {
                    Ok(id) if id == first + terminals.len() => {}
                    Ok(_) => return error("#TERMINAL numbers must count up from 0"),
                    Err(_) => return error("#TERMINAL needs a number"),
                }
                open = Some((Builder::new(encoding), number));
            }
            (Some(Directive::Terminal(_)), Some(_)) => {
                return error("#ENDTERMINAL is missing before this #TERMINAL");
            }
            (Some(Directive::EndTerminal), Some(_)) => {
                terminals.extend(open.take().map(|(builder, _)| builder.finish()));
            }
            (Some(Directive::Group(kind, rest)), Some((builder, _))) => {
                match parse_arguments(kind, rest) {
                    Ok((argument, flags)) => builder.start_group(kind, argument, flags),
                    Err(reason) => return error(reason),
                }
            }
            (None, Some((builder, _))) => match builder.current() {
                None if line.is_empty() => {}
                None => return error("text must follow a group, such as #INFORMATION"),
                Some(group) if group.kind == PICTURE && group.flags & CENTER != 0 => {
                    if !line.is_empty() {
                        return error("a centered #PICT cannot have text");
                    }
                }
                Some(_) => builder.add_line(line)?,
            },
            (None, None) if line.is_empty() => {}
            (_, None) => return error("expected #TERMINAL"),
        }
    }
    match open {
        Some((_, line)) => Err(Error::TerminalSyntax {
            line,
            reason: "#ENDTERMINAL is missing for this #TERMINAL",
        }),
        None => Ok(terminals),
    }
}

/// Reads what follows the name of a group.
///
/// # Returns
///
/// The argument, or -1 without one, and the flags.
fn parse_arguments(kind: i16, rest: &str) -> std::result::Result<(i16, i16), &'static str> {
    if !has_argument(kind) {
        return Ok((-1, 0));
    }
    let mut words = rest.split_whitespace();
    let argument = match words.next() {
        None => -1,
        Some(word) => word
            .parse()
            .map_err(|_| "the argument must be a number from -32768 to 32767")?,
    };
    let flags = match words.next() {
        Some("RIGHT") if kind == PICTURE => RIGHT,
        Some("CENTER") if kind == PICTURE => CENTER,
        Some(_) if kind == PICTURE => return Err("only RIGHT or CENTER can follow the number"),
        _ => 0,
    };
    Ok((argument, flags))
}

/// Builds a terminal from the lines of its text form.
struct Builder {
    terminal: Terminal,
    style: Style,
    encoding: TextEncoding,
}

impl Builder {
    fn new(encoding: TextEncoding) -> Self {
        Self {
            terminal: Terminal {
                groups: Vec::new(),
                changes: Vec::new(),
                text: Vec::new(),
            },
            style: Style::default(),
            encoding,
        }
    }

    /// Returns the group that is being read.
    fn current(&self) -> Option<&Group> {
        self.terminal.groups.last()
    }

    fn start_group(&mut self, kind: i16, argument: i16, flags: i16) {
        self.finish_group();
        self.style = Style::default();
        self.terminal.groups.push(Group {
            flags,
            kind,
            argument,
            start: self.terminal.text.len(),
            length: 0,
            line_count: 0,
        });
    }

    fn finish_group(&mut self) {
        let terminal = &mut self.terminal;
        if let Some(group) = terminal.groups.last_mut() {
            group.line_count = line_count(group, &terminal.text[group.start..], self.encoding);
            terminal.text.push(0);
            group.length = terminal.text.len() - group.start;
        }
    }

    fn add_line(&mut self, line: &str) -> Result<()> {
        let mut rest = line;
        while !rest.is_empty() {
            if let Some((length, apply)) = code(rest) {
                apply(&mut self.style);
                self.terminal.changes.push(Change {
                    position: self.terminal.text.len(),
                    style: self.style,
                });
                rest = &rest[length..];
                continue;
            }
            // Up to the next `$`, not counting one at the start.
            let length = rest
                .char_indices()
                .skip(1)
                .find(|&(_, character)| character == '$')
                .map_or(rest.len(), |(index, _)| index);
            let bytes = self.encoding.encode(&rest[..length])?;
            self.terminal.text.extend(bytes);
            rest = &rest[length..];
        }
        self.terminal.text.push(b'\r');
        Ok(())
    }

    fn finish(mut self) -> Terminal {
        self.finish_group();
        self.terminal
    }
}
