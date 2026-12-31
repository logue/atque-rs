//! Looks for mistakes in the terminals of a scenario folder.
//!
//! This is independent of a merge, which stops at the first mistake and accepts
//! everything that the game can read. Here all of them are found, and also what
//! is valid but probably not meant that way.

use std::fmt;

use crate::encoding::TextEncoding;
use crate::message::Language;
use crate::scenario::{Files, folder_encoding, read_text, settings};
use crate::terminal::{self, text};
use crate::{Error, Result};

/// End of the names of the files that are checked.
const EXTENSION: &str = ".term.txt";
/// Fewest words of a terminal that is reported as not translated. Shorter ones
/// are often names and commands that stay in English.
const MIN_WORDS: usize = 8;

/// A place in a terminal text file that needs attention.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// Path in the scenario folder, or empty after [`check_text`].
    pub path: String,
    /// Line, counted from 1.
    pub line: usize,
    /// Column, counted in characters from 1.
    pub column: usize,
    /// What is wrong.
    pub kind: FindingKind,
}

/// Kinds of [`Finding`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FindingKind {
    /// The file cannot be merged.
    Mistake(Error),
    /// The line is shown as text, but looks like the name of a group.
    UnknownGroup {
        /// The name in the file.
        found: String,
        /// The name that is probably meant.
        expected: &'static str,
    },
    /// The characters are shown as text, but look like a color code.
    UnknownCode(String),
    /// The terminal has only Latin letters, while others are translated.
    Untranslated {
        /// Number of the terminal.
        terminal: usize,
    },
    /// A character of an English scenario was read in another encoding.
    WesternCharacter {
        /// The character in the file.
        found: char,
        /// The character of the English scenario.
        original: char,
    },
}

/// How serious a [`Finding`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// A merge fails.
    Error,
    /// A merge works, but the game may not show what is meant.
    Warning,
}

impl Finding {
    /// Returns how serious the finding is.
    #[must_use]
    pub fn severity(&self) -> Severity {
        match self.kind {
            FindingKind::Mistake(_) => Severity::Error,
            _ => Severity::Warning,
        }
    }

    /// Returns what is wrong, without the place, as a sentence for the user.
    ///
    /// # Arguments
    ///
    /// * `language` - Language of the sentence.
    #[must_use]
    pub fn message(&self, language: Language) -> String {
        match (language, &self.kind) {
            (_, FindingKind::Mistake(error)) => error.message_without_place(language),
            (Language::English, FindingKind::UnknownGroup { found, expected }) => {
                format!("#{found} is shown as text; did you mean #{expected}?")
            }
            (Language::Japanese, FindingKind::UnknownGroup { found, expected }) => {
                format!(
                    "「#{found}」は本文として表示されます。「#{expected}」の間違いではありませんか？"
                )
            }
            (Language::English, FindingKind::UnknownCode(code)) => {
                format!("{code} is shown as text; colors are $C0 to $C7")
            }
            (Language::Japanese, FindingKind::UnknownCode(code)) => {
                format!("「{code}」は本文として表示されます。色のコードは$C0から$C7までです。")
            }
            (Language::English, FindingKind::Untranslated { terminal }) => {
                format!("terminal {terminal} does not seem to be translated")
            }
            (Language::Japanese, FindingKind::Untranslated { terminal }) => {
                format!("ターミナル{terminal}は翻訳されていないようです。")
            }
            (Language::English, FindingKind::WesternCharacter { found, original }) => {
                let original = describe(*original, "a no-break space");
                format!("{found} may be a garbled character of the English text: {original}")
            }
            (Language::Japanese, FindingKind::WesternCharacter { found, original }) => {
                let original = describe(*original, "改行しない空白");
                format!("「{found}」は、英語版の文字が化けたもののようです。元の文字：{original}")
            }
        }
    }
}

/// `path:line:column: severity: message`, which many editors can open.
impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let severity = match self.severity() {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let message = self.message(Language::English);
        let (path, line, column) = (&self.path, self.line, self.column);
        if !path.is_empty() {
            write!(f, "{path}:")?;
        }
        write!(f, "{line}:{column}: {severity}: {message}")
    }
}

/// Makes an invisible character readable.
fn describe(character: char, space: &str) -> String {
    match character {
        '\u{A0}' => space.to_owned(),
        _ => character.to_string(),
    }
}

/// Checks the terminals of a scenario folder.
///
/// # Arguments
///
/// * `files` - Files of the folder. Only `atque.toml` and the `.term.txt` files
///   are read.
/// * `encoding` - Encoding for the text in the scenario. `None` chooses it
///   like a merge.
///
/// # Returns
///
/// The findings, in the order of the files and lines.
///
/// # Errors
///
/// Fails if `atque.toml` cannot be read. Mistakes in the terminals are findings.
///
/// # Examples
///
/// ```
/// use atque::{lint, scenario::Files};
///
/// let text = "#TERMINAL 0\n#INFOMATION\nHello\n#ENDTERMINAL 0\n";
/// let files = Files::from([("00 a/a.term.txt".to_owned(), text.into())]);
/// let findings = lint::check(&files, None)?;
/// assert_eq!(
///     findings[1].to_string(),
///     "00 a/a.term.txt:2:1: warning: #INFOMATION is shown as text; did you mean #INFORMATION?"
/// );
/// # Ok::<(), atque::Error>(())
/// ```
pub fn check(files: &Files, encoding: Option<TextEncoding>) -> Result<Vec<Finding>> {
    let settings = settings::Settings::of(files)?;
    let (encoding, _) = folder_encoding(files, &settings, encoding);

    let texts = files
        .iter()
        .filter(|(path, _)| path.ends_with(EXTENSION))
        .map(|(path, data)| (path.as_str(), read_text(data)));
    Ok(check_all(texts, encoding))
}

/// Checks the terminals of one level, as a text editor needs it.
///
/// # Arguments
///
/// * `text` - Content of a `.term.txt` file, or the text of
///   [`ScenarioFile::terminals`](crate::scenario::ScenarioFile::terminals).
/// * `encoding` - Encoding for the text in the scenario.
///
/// # Returns
///
/// The findings in the order of the lines, with an empty path. A terminal is
/// reported as not translated only if another one in the text is translated.
///
/// # Examples
///
/// ```
/// use atque::{encoding::TextEncoding, lint};
///
/// let text = "#TERMINAL 0\n#INFORMATION\n😀\n#ENDTERMINAL 0\n";
/// let findings = lint::check_text(text, TextEncoding::ShiftJis);
/// assert_eq!((findings[0].line, findings[0].column), (3, 1));
/// ```
pub fn check_text(text: &str, encoding: TextEncoding) -> Vec<Finding> {
    check_all([("", Ok(text.to_owned()))], encoding)
}

/// Checks the content of several files, given with their paths.
fn check_all<'a>(
    texts: impl IntoIterator<Item = (&'a str, Result<String>)>,
    encoding: TextEncoding,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut untranslated = Vec::new();
    let mut has_translation = false;
    for (path, content) in texts {
        let start = findings.len();
        let mut add = |line, column, kind| {
            findings.push(Finding {
                path: path.to_owned(),
                line,
                column,
                kind,
            });
        };
        let content = match content {
            Ok(content) => text::normalize(&content),
            Err(error) => {
                add(1, 1, FindingKind::Mistake(error));
                continue;
            }
        };
        for (line, error) in terminal::mistakes(&content, encoding) {
            let column = match error {
                Error::Unencodable { column, .. } => column,
                _ => 1,
            };
            add(line, column, FindingKind::Mistake(error));
        }
        for (line, number) in content.lines().zip(1..) {
            if line.starts_with(';') {
                continue;
            }
            if let Some((column, found, expected)) = unknown_group(line) {
                add(
                    number,
                    column,
                    FindingKind::UnknownGroup { found, expected },
                );
            }
            for (column, code) in unknown_codes(line) {
                add(number, column, FindingKind::UnknownCode(code));
            }
            for (column, found, original) in western_characters(line, encoding) {
                let kind = FindingKind::WesternCharacter { found, original };
                add(number, column, kind);
            }
        }
        for (line, terminal, content) in contents(&content) {
            if content.contains(is_translated) {
                has_translation = true;
            } else if words(&content) >= MIN_WORDS {
                untranslated.push(Finding {
                    path: path.to_owned(),
                    line,
                    column: 1,
                    kind: FindingKind::Untranslated { terminal },
                });
            }
        }
        findings[start..].sort_by_key(|finding| (finding.line, finding.column));
    }
    // An English scenario is not a translation that has been forgotten.
    if has_translation {
        findings.append(&mut untranslated);
        findings.sort_by(|a, b| (&a.path, a.line, a.column).cmp(&(&b.path, b.line, b.column)));
    }
    findings
}

/// Returns whether a character shows that a text is not in a Western language.
/// This does not depend on the language, so that Chinese works like Japanese.
fn is_translated(character: char) -> bool {
    matches!(character,
        '\u{3040}'..='\u{30FF}' // kana
        | '\u{3100}'..='\u{312F}' // Bopomofo
        | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' // Chinese characters
        | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{3FFFF}'
        | '\u{AC00}'..='\u{D7AF}' // Hangul
    )
}

/// Counts words of at least two Latin letters.
fn words(text: &str) -> usize {
    text.split(|character: char| !character.is_ascii_alphabetic() && character != '\'')
        .filter(|word| word.len() > 1)
        .count()
}

/// Returns the line, number and shown text of each terminal.
fn contents(text: &str) -> Vec<(usize, usize, String)> {
    let mut contents: Vec<(usize, usize, String)> = Vec::new();
    for (line, number) in text.lines().zip(1..) {
        match text::directive(line) {
            Some(text::Directive::Terminal(_)) => {
                contents.push((number, contents.len(), String::new()));
            }
            None if !line.starts_with(';') => {
                if let Some((_, _, content)) = contents.last_mut() {
                    content.extend(shown(line).map(|(_, character)| character));
                    content.push('\n');
                }
            }
            _ => {}
        }
    }
    contents
}

/// Returns the characters of a line without its codes, and their columns.
fn shown(line: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut code_end = 0;
    line.char_indices()
        .zip(1..)
        .filter_map(move |((index, character), column)| {
            if index < code_end {
                return None;
            }
            if let Some(length) = text::code_length(&line[index..]) {
                code_end = index + length;
                return None;
            }
            Some((column, character))
        })
}

/// Finds a line that looks like the name of a group, but is none.
///
/// # Returns
///
/// The column, the name in the line and the one that is probably meant.
fn unknown_group(line: &str) -> Option<(usize, String, &'static str)> {
    if text::directive(line).is_some() {
        return None;
    }
    let start = line.trim_start();
    let column = line.chars().count() - start.chars().count() + 1;
    let words: Vec<_> = start
        .strip_prefix(['#', '＃'])?
        .split_whitespace()
        .collect();
    text::directive_names().find_map(|name| {
        let count = name.split(' ').count();
        let found = words.get(..count)?.join(" ");
        // The number may follow without a space.
        let found = found.trim_end_matches(|character: char| character.is_ascii_digit());
        let close = distance(&found.to_uppercase(), name) <= name.len() / 5;
        close.then(|| (column, found.to_owned(), name))
    })
}

/// Counts the characters to insert, delete or replace to get from `a` to `b`.
fn distance(a: &str, b: &str) -> usize {
    let mut row: Vec<_> = (0..=b.chars().count()).collect();
    for (index, a) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = index + 1;
        for (column, b) in b.chars().enumerate() {
            let replaced = diagonal + usize::from(a != b);
            diagonal = row[column + 1];
            row[column + 1] = replaced.min(diagonal + 1).min(row[column] + 1);
        }
    }
    row[row.len() - 1]
}

/// Finds `$C` without a color, and `$c` with one.
fn unknown_codes(line: &str) -> Vec<(usize, String)> {
    let shown: Vec<_> = shown(line).collect();
    let mut codes = Vec::new();
    for (index, &(column, character)) in shown.iter().enumerate() {
        // Characters that a code separates do not belong together.
        let next = |offset: usize| {
            shown
                .get(index + offset)
                .filter(|next| next.0 == column + offset)
                .map(|next| next.1)
        };
        let wrong = match (character, next(1)) {
            ('$', Some('C')) => true,
            ('$', Some('c')) => next(2).is_some_and(|color| color.is_digit(8)),
            _ => false,
        };
        if wrong {
            let code = (0..3).map_while(next).collect();
            codes.push((column, code));
        }
    }
    codes
}

/// Finds one or two characters in Western text that only make sense in Mac OS
/// Roman, such as `ﾕ` in `Itﾕs`, which was an apostrophe.
///
/// # Returns
///
/// The columns, the characters, and those of Mac OS Roman.
fn western_characters(line: &str, encoding: TextEncoding) -> Vec<(usize, char, char)> {
    let shown: Vec<_> = shown(line).collect();
    let original = |character| encoding.western_character(character);
    let mut found = Vec::new();
    let mut index = 0;
    while index < shown.len() {
        let length = shown[index..]
            .iter()
            .take_while(|(_, character)| original(*character).is_some())
            .count();
        let before = index.checked_sub(1).map(|before| shown[before].1);
        let after = shown.get(index + length).map(|after| after.1);
        let letter = |side: Option<char>| side.is_some_and(|side| side.is_ascii_alphabetic());
        let western = |side: Option<char>| side.is_none_or(|side| side.is_ascii());
        if (1..=2).contains(&length)
            && (letter(before) || letter(after))
            && western(before)
            && western(after)
        {
            for &(column, character) in &shown[index..index + length] {
                found.extend(original(character).map(|original| (column, character, original)));
            }
        }
        index += length.max(1);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks one file, which has the given lines in a terminal.
    fn lint(lines: &str) -> Vec<(usize, usize, FindingKind)> {
        let text = format!("#TERMINAL 0\n#INFORMATION\n{lines}\n#ENDTERMINAL 0\n");
        let files = Files::from([("00 a/a.term.txt".to_owned(), text.into())]);
        let findings = check(&files, None).unwrap();
        findings
            .into_iter()
            .map(|finding| (finding.line, finding.column, finding.kind))
            .collect()
    }

    #[test]
    fn a_single_text_gives_the_same_findings() {
        let text = "#TERMINAL 0\r\n#INFOMATION\r\nティコ5$Cの\r\n";
        let files = Files::from([("00 a/a.term.txt".to_owned(), text.into())]);
        let mut expected = check(&files, None).unwrap();
        assert!(expected.len() >= 3);
        for finding in &mut expected {
            finding.path.clear();
        }
        assert_eq!(check_text(text, TextEncoding::ShiftJis), expected);
        assert!(expected[0].to_string().starts_with(char::is_numeric));
    }

    #[test]
    fn misspelled_groups_are_found() {
        for (line, column, found, expected) in [
            ("#INFOMATION", 1, "INFOMATION", "INFORMATION"),
            ("#pict 100", 1, "pict", "PICT"),
            ("#PICT100", 1, "PICT", "PICT"),
            ("　＃PICT　100", 2, "PICT", "PICT"),
            (
                "#INTERLEVEL TELEPROT 3",
                1,
                "INTERLEVEL TELEPROT",
                "INTERLEVEL TELEPORT",
            ),
        ] {
            let (found, kind) = (
                found.to_owned(),
                FindingKind::UnknownGroup {
                    found: found.to_owned(),
                    expected,
                },
            );
            assert_eq!(lint(line), [(3, column, kind)], "{found}");
        }
        for line in [
            "　#ref削除済み",
            "#1",
            "#",
            "@#$bしん",
            "$C0#INFOMATION",
            ";#INFOMATION",
        ] {
            assert_eq!(lint(line), [], "{line}");
        }
    }

    #[test]
    fn broken_color_codes_are_found() {
        let code = |code: &str| FindingKind::UnknownCode(code.to_owned());
        assert_eq!(
            lint("$C1$Iティコ5$i$Cのほうが$C8、$c2"),
            [
                (3, 12, code("$Cの")),
                (3, 18, code("$C8")),
                (3, 22, code("$c2"))
            ]
        );
        assert_eq!(lint("$5 $$ $$C0b $ cat 日本$B太$b"), []);
    }

    #[test]
    fn garbled_western_characters_are_found() {
        let kind = |found, original| FindingKind::WesternCharacter { found, original };
        assert_eq!(
            lint("ﾒIt$Bﾕs"),
            [(3, 1, kind('ﾒ', '“')), (3, 6, kind('ﾕ', '’'))]
        );
        assert_eq!(lint("ｱﾙﾌｧ hﾗﾜ私 と$uﾇ @3 ﾊ 1ﾊ2"), []);
    }

    #[test]
    fn forgotten_terminals_are_found_in_translations() {
        let english =
            "#TERMINAL 0\n#END\nThis one has more than eight words in it.\n#ENDTERMINAL 0\n";
        let short = "#TERMINAL 1\n#END\nLogon refused\n#ENDTERMINAL 1\n";
        let mut files =
            Files::from([("a.term.txt".to_owned(), format!("{english}{short}").into())]);
        assert_eq!(check(&files, None).unwrap(), []);
        // Japanese, and Chinese in a scenario of the future.
        for text in ["接続中", "連線中"] {
            let text = format!("#TERMINAL 0\n#END\n{text}\n#ENDTERMINAL 0\n");
            files.insert("b.term.txt".to_owned(), text.into());
            let findings = check(&files, Some(TextEncoding::Utf8)).unwrap();
            assert_eq!(findings.len(), 1);
            assert_eq!(findings[0].kind, FindingKind::Untranslated { terminal: 0 });
        }
    }

    #[test]
    fn all_mistakes_are_found() {
        let text = "x\ny\n#TERMINAL 0\nno group\nstill none\n#END\n한 한\n#TERMINAL 5\n\
                    #PICT 1 CENTER\ntext\nmore\n#PICT x\nA\n#ENDTERMINAL 5\n#TERMINAL 6\n#END\n";
        let files = Files::from([
            ("a.term.txt".to_owned(), text.into()),
            ("b.term.txt".to_owned(), vec![0xFF]),
        ]);
        let findings = check(&files, None).unwrap();
        assert!(
            findings
                .iter()
                .all(|finding| finding.severity() == Severity::Error)
        );
        let places: Vec<_> = findings
            .iter()
            .map(|f| (&f.path[..1], f.line, f.column))
            .collect();
        assert_eq!(
            places,
            [
                ("a", 1, 1),
                ("a", 4, 1),
                ("a", 7, 1),
                ("a", 8, 1), // #ENDTERMINAL is missing
                ("a", 8, 1), // The number should be 1.
                ("a", 10, 1),
                ("a", 12, 1),
                ("a", 15, 1),
                ("b", 1, 1),
            ]
        );
        assert_eq!(
            findings[2].message(Language::Japanese),
            "「한」はShift_JISにない文字です。"
        );
        assert_eq!(
            findings[1].to_string(),
            "a.term.txt:4:1: error: text must follow a group, such as #INFORMATION"
        );
    }
}
