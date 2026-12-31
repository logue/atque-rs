//! Settings of the app, in a TOML file that can also be edited by hand.

use std::fs;
use std::path::Path;

use atque::Language;
use atque::terminal::{self, MARATHON_COLORS, RUBICON_COLORS, Rgb};
use serde::{Deserialize, Serialize};

use crate::files;

/// Name of the settings file.
pub const FILE: &str = "settings.toml";

/// Text color, written as `#rrggbb`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Color(Rgb);

/// Colors for `$C0` to `$C7`.
pub type Colors = [Color; 8];

impl From<Color> for String {
    fn from(Color([red, green, blue]): Color) -> Self {
        format!("#{red:02x}{green:02x}{blue:02x}")
    }
}

impl TryFrom<String> for Color {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        text.strip_prefix('#')
            .filter(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .map(|value| Self([(value >> 16) as u8, (value >> 8) as u8, value as u8]))
            .ok_or_else(|| format!("{text:?} is not a color such as \"#00ff00\""))
    }
}

/// Sets of text colors to choose from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Scheme {
    /// The colors of Marathon
    #[default]
    Marathon,
    /// The colors of Marathon RubiconX
    Rubicon,
    /// The colors of the user
    Custom,
}

/// Text colors of terminals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TerminalColors {
    /// Set in use
    scheme: Scheme,
    /// Colors of the user, which stay when another set is in use
    custom: Colors,
}

impl Default for TerminalColors {
    fn default() -> Self {
        Self {
            scheme: Scheme::default(),
            custom: MARATHON_COLORS.map(Color),
        }
    }
}

/// Content of the settings file.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
struct Settings {
    terminal_colors: TerminalColors,
}

/// Text colors for the settings screen.
#[derive(Debug, Serialize)]
pub struct LoadedColors {
    /// Stored colors, or the default ones
    #[serde(flatten)]
    colors: TerminalColors,
    /// Colors of Marathon
    marathon: Colors,
    /// Colors of Marathon RubiconX
    rubicon: Colors,
    /// Why the settings file cannot be used
    error: Option<String>,
}

/// Reads the settings file. Without one, the default colors are used.
pub fn load(path: &Path, language: Language) -> LoadedColors {
    let (settings, error) = match read(path, language) {
        Ok(settings) => (settings, None),
        Err(error) => (Settings::default(), Some(error)),
    };
    LoadedColors {
        colors: settings.terminal_colors,
        marathon: MARATHON_COLORS.map(Color),
        rubicon: RUBICON_COLORS.map(Color),
        error,
    }
}

/// Does the work of [`load`].
fn read(path: &Path, language: Language) -> Result<Settings, String> {
    if fs::exists(path).is_ok_and(|exists| !exists) {
        return Ok(Settings::default());
    }
    let data = files::read(path).map_err(|error| error.message(language))?;
    toml::from_slice(&data).map_err(|error| {
        let path = path.display();
        match language {
            Language::English => format!("{path}: {error}"),
            Language::Japanese => format!("{path}：設定を読み取れません。\n{error}"),
        }
    })
}

/// Writes the settings file.
pub fn save(path: &Path, colors: TerminalColors, language: Language) -> Result<(), String> {
    let settings = Settings {
        terminal_colors: colors,
    };
    let text = toml::to_string_pretty(&settings).map_err(|error| error.to_string())?;
    if let Some(folder) = path.parent() {
        // If this fails, writing the file does, too, and has the better message.
        let _ = fs::create_dir_all(folder);
    }
    files::write_file(path, text.as_bytes()).map_err(|error| error.message(language))
}

/// Replaces the colors that an MML file sets, or returns `None` without any.
pub fn import(path: &Path, colors: &Colors, language: Language) -> Result<Option<Colors>, String> {
    let data = files::read(path).map_err(|error| error.message(language))?;
    // The colors are ASCII. Comments may have any encoding.
    let script = String::from_utf8_lossy(&data);
    let colors = terminal::override_colors(colors.map(|Color(color)| color), &script);
    Ok(colors.map(|colors| colors.map(Color)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_survive_saving() {
        let dir = std::env::temp_dir().join(format!("atque-settings-{}", std::process::id()));
        // The folder does not exist when the app runs for the first time.
        let path = dir.join("new").join(FILE);
        let loaded = load(&path, Language::English);
        assert_eq!(loaded.colors, TerminalColors::default());
        assert_eq!(loaded.error, None);

        let mml = dir.join("a.mml");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            &mml,
            "<interface><color index='22' red='1' blue='0'/></interface>",
        )
        .unwrap();
        let custom = import(&mml, &loaded.marathon, Language::English)
            .unwrap()
            .unwrap();
        assert_eq!(String::from(custom[4]), "#ffb000");
        assert_eq!(custom[5], loaded.marathon[5]);
        fs::write(&mml, "<marathon/>").unwrap();
        assert_eq!(import(&mml, &custom, Language::English), Ok(None));

        let colors = TerminalColors {
            scheme: Scheme::Custom,
            custom,
        };
        save(&path, colors.clone(), Language::English).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(
            text.starts_with("[terminal-colors]\nscheme = \"custom\"\n"),
            "{text}"
        );
        assert_eq!(load(&path, Language::English).colors, colors);

        // Edited by hand: a missing value has its default, a wrong one is reported.
        fs::write(&path, "[terminal-colors]\nscheme = \"rubicon\"\n").unwrap();
        assert_eq!(
            load(&path, Language::English).colors.scheme,
            Scheme::Rubicon
        );
        for wrong in ["scheme = \"x\"", "custom = [\"#fff\"]", "color = 1"] {
            fs::write(&path, format!("[terminal-colors]\n{wrong}\n")).unwrap();
            let loaded = load(&path, Language::Japanese);
            assert_eq!(loaded.colors, TerminalColors::default());
            assert!(loaded.error.unwrap().contains("設定を読み取れません"));
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn colors_have_six_digits() {
        for text in [
            "", "00ff00", "#fff", "#00ff0g", "#+0ff00", "#00ff000", "#あ",
        ] {
            assert!(Color::try_from(text.to_owned()).is_err(), "{text}");
        }
        assert_eq!(
            Color::try_from("#A4adEB".to_owned()),
            Ok(Color(RUBICON_COLORS[4]))
        );
    }
}
