//! `atque.toml`: what the folder layout of the original Atque cannot hold.
//!
//! The original Atque ignores the file, and a folder without it can be merged.

use super::{Files, PictureMode, at, read_text};
use crate::encoding::TextEncoding;
use crate::{Error, Result};

/// Name of the settings file.
pub(super) const SETTINGS_FILE: &str = "atque.toml";

/// Where the resources of a scenario are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
    /// In the resource fork of a MacBinary file.
    Fork,
    /// In the WAD, as in the Windows 95 version.
    Wad,
}

/// Settings of a scenario folder. Missing ones have defaults.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Settings {
    pub encoding: Option<TextEncoding>,
    pub resources: Option<Placement>,
    /// How to store new pictures.
    pub pictures: Option<PictureMode>,
    /// Name inside of the scenario file.
    pub name: Option<String>,
    /// File type of Mac OS.
    pub file_type: Option<String>,
    /// Creator of the file in Mac OS.
    pub creator: Option<String>,
    /// Numbers of the pictures with twice the width of their frame.
    pub cinemascope: Vec<i16>,
}

const ENCODINGS: [(&str, TextEncoding); 3] = [
    ("shift-jis", TextEncoding::ShiftJis),
    ("mac-roman", TextEncoding::MacRoman),
    ("utf-8", TextEncoding::Utf8),
];
const PLACEMENTS: [(&str, Placement); 2] = [("fork", Placement::Fork), ("wad", Placement::Wad)];
const PICTURE_MODES: [(&str, PictureMode); 2] = [
    ("legacy", PictureMode::Legacy),
    ("embed", PictureMode::Embed),
];

impl Settings {
    /// Reads the settings of a scenario folder. Without the file, all are missing.
    pub(crate) fn of(files: &Files) -> Result<Self> {
        files.get(SETTINGS_FILE).map_or_else(
            || Ok(Self::default()),
            |data| {
                at(
                    SETTINGS_FILE,
                    read_text(data).and_then(|text| Self::parse(&text)),
                )
            },
        )
    }

    /// Returns the encoding of the text in the scenario.
    pub(crate) fn encoding(&self) -> TextEncoding {
        self.encoding.unwrap_or(TextEncoding::ShiftJis)
    }

    /// Reads the file. This is the part of TOML that [`Self::to_text`] uses:
    /// comments, and keys with a string or a list of numbers.
    pub(super) fn parse(text: &str) -> Result<Self> {
        const BAD_LINE: Error = Error::Invalid("line that is not like key = \"value\"");
        let mut settings = Self::default();
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line.split_once('=').ok_or(BAD_LINE)?;
            let (key, value) = (key.trim(), value.trim());
            if key == "cinemascope" {
                settings.cinemascope = numbers(value).ok_or(Error::Invalid(
                    "list that is not like cinemascope = [200, 201]",
                ))?;
                continue;
            }
            let value = unquote(value).ok_or(BAD_LINE)?;
            match key {
                "encoding" => settings.encoding = Some(find(&ENCODINGS, &value)?),
                "resources" => settings.resources = Some(find(&PLACEMENTS, &value)?),
                "pictures" => settings.pictures = Some(find(&PICTURE_MODES, &value)?),
                "name" => settings.name = Some(value),
                "type" => settings.file_type = Some(value),
                "creator" => settings.creator = Some(value),
                _ => return Err(Error::Invalid("unknown key")),
            }
        }
        Ok(settings)
    }

    pub(super) fn to_text(&self) -> String {
        let encoding = self.encoding.and_then(|value| name_of(&ENCODINGS, value));
        let resources = self.resources.and_then(|value| name_of(&PLACEMENTS, value));
        let pictures = self
            .pictures
            .and_then(|value| name_of(&PICTURE_MODES, value));
        let mut text = "# Settings of Atque-rs for merging this folder\n".to_owned();
        for (key, value) in [
            ("encoding", encoding),
            ("resources", resources),
            ("pictures", pictures),
            ("name", self.name.as_deref()),
            ("type", self.file_type.as_deref()),
            ("creator", self.creator.as_deref()),
        ] {
            if let Some(value) = value {
                let value = value.replace('\\', "\\\\").replace('"', "\\\"");
                text.push_str(&format!("{key} = \"{value}\"\n"));
            }
        }
        if !self.cinemascope.is_empty() {
            let numbers: Vec<_> = self.cinemascope.iter().map(ToString::to_string).collect();
            let numbers = numbers.join(", ");
            text.push_str("# Pictures of 614 pixels that fill the whole terminal\n");
            text.push_str(&format!("cinemascope = [{numbers}]\n"));
        }
        text
    }
}

fn find<T: Copy>(names: &[(&str, T)], name: &str) -> Result<T> {
    names
        .iter()
        .find(|(known, _)| *known == name)
        .map(|&(_, value)| value)
        .ok_or(Error::Invalid("unknown value"))
}

fn name_of<T: PartialEq>(names: &[(&'static str, T)], value: T) -> Option<&'static str> {
    names
        .iter()
        .find(|(_, known)| *known == value)
        .map(|&(name, _)| name)
}

/// Reads a list of numbers in square brackets.
fn numbers(value: &str) -> Option<Vec<i16>> {
    let (list, rest) = value.strip_prefix('[')?.split_once(']')?;
    let rest = rest.trim_start();
    if !(rest.is_empty() || rest.starts_with('#')) {
        return None;
    }
    let list = list.trim();
    let list = list.strip_suffix(',').unwrap_or(list);
    if list.is_empty() {
        return Some(Vec::new());
    }
    list.split(',')
        .map(|number| number.trim().parse().ok())
        .collect()
}

/// Returns the content of a string in quotes.
fn unquote(value: &str) -> Option<String> {
    let mut characters = value.strip_prefix('"')?.chars();
    let mut content = String::new();
    loop {
        match characters.next()? {
            '"' => break,
            '\\' => match characters.next()? {
                character @ ('"' | '\\') => content.push(character),
                _ => return None,
            },
            character => content.push(character),
        }
    }
    let rest = characters.as_str().trim_start();
    (rest.is_empty() || rest.starts_with('#')).then_some(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive() {
        let settings = Settings {
            encoding: Some(TextEncoding::ShiftJis),
            resources: Some(Placement::Wad),
            pictures: Some(PictureMode::Embed),
            name: Some("a \"b\" \\ # 日本".to_owned()),
            file_type: Some("sce2".to_owned()),
            creator: Some("26.∞".to_owned()),
            cinemascope: vec![201, -5],
        };
        assert_eq!(Settings::parse(&settings.to_text()).unwrap(), settings);
        assert_eq!(Settings::parse("").unwrap(), Settings::default());
    }

    #[test]
    fn mistakes_are_errors() {
        for text in [
            "name",
            "name = a",
            "name = \"a",
            "name = \"a\" b",
            "encoding = \"ascii\"",
            "color = \"red\"",
            "cinemascope = 201",
            "cinemascope = [a]",
            "cinemascope = [1, 40000]",
        ] {
            assert!(Settings::parse(text).is_err(), "{text}");
        }
    }
}
