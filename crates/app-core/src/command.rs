//! Tauri Command Handlers
//!
//! This module contains all Tauri commands that can be invoked from the frontend.

use std::path::{Path, PathBuf};

use atque::Language;
use atque::encoding::TextEncoding;
use atque::lint::{self, Severity};
use atque::scenario::{self, MergeOptions, PictureMode, Warning};
use atque_desktop_lib::{LogLevel, send_log_with_handle};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::files::{self, FileError};

/// Text encodings that the frontend can choose.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Encoding {
    /// Japanese scenarios
    ShiftJis,
    /// English and other Western scenarios
    MacRoman,
    /// Scenarios with UTF-8 text
    #[serde(rename = "utf-8")]
    Utf8,
}

impl From<Encoding> for TextEncoding {
    fn from(encoding: Encoding) -> Self {
        match encoding {
            Encoding::ShiftJis => Self::ShiftJis,
            Encoding::MacRoman => Self::MacRoman,
            Encoding::Utf8 => Self::Utf8,
        }
    }
}

/// Ways to store pictures that the frontend can choose.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pictures {
    /// Convert to PICT bitmaps, for every version of the game
    Legacy,
    /// Embed the PNG files, for Aleph One only
    Embed,
}

impl From<Pictures> for PictureMode {
    fn from(pictures: Pictures) -> Self {
        match pictures {
            Pictures::Legacy => Self::Legacy,
            Pictures::Embed => Self::Embed,
        }
    }
}

/// Languages of the frontend, for errors and warnings.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Locale {
    /// English
    En,
    /// Japanese
    Ja,
}

impl From<Locale> for Language {
    fn from(locale: Locale) -> Self {
        match locale {
            Locale::En => Self::English,
            Locale::Ja => Self::Japanese,
        }
    }
}

/// What a split wrote.
#[derive(Debug, Serialize)]
pub struct SplitReport {
    /// Number of files
    count: usize,
    /// Messages about data that needs attention
    warnings: Vec<String>,
}

/// What a merge wrote.
#[derive(Debug, Serialize)]
pub struct MergeReport {
    /// Size of the scenario file in bytes
    size: usize,
    /// Messages about data that needs attention
    warnings: Vec<String>,
}

/// A place in a terminal text file that needs attention.
#[derive(Debug, Serialize)]
pub struct Finding {
    /// Path in the scenario folder
    path: String,
    /// Line, counted from 1
    line: usize,
    /// Column, counted from 1
    column: usize,
    /// `error` if a merge fails, otherwise `warning`
    severity: &'static str,
    /// What is wrong
    message: String,
}

/// Get the application version
///
/// # Returns
/// * `Ok(String)` - The application version
#[tauri::command]
pub async fn get_app_version() -> Result<String, String> {
    Ok(env!("CARGO_PKG_VERSION").to_string())
}

/// Splits a scenario file into a folder of editable files.
///
/// # Arguments
/// * `scenario` - Path of the scenario file
/// * `folder` - Path of the folder to write, which must be new or empty
/// * `encoding` - Encoding of the text in the scenario, or `None` to detect it
/// * `locale` - Language of errors and warnings
/// * `app` - Tauri application handle
///
/// # Errors
/// The message to show, with the path of the file at fault.
#[tauri::command]
pub async fn split_scenario(
    scenario: PathBuf,
    folder: PathBuf,
    encoding: Option<Encoding>,
    locale: Locale,
    app: AppHandle,
) -> Result<SplitReport, String> {
    run(app, "Split", move || {
        split(&scenario, &folder, encoding, locale.into())
    })
    .await
}

/// Merges a folder into a scenario file.
///
/// An existing file is replaced: the save dialog has already asked about it.
///
/// # Arguments
/// * `folder` - Path of a folder made by a split
/// * `scenario` - Path of the scenario file to write
/// * `encoding` - Encoding for the text, or `None` for the one of the folder
/// * `pictures` - How to store pictures, or `None` for the way of the folder
/// * `locale` - Language of errors and warnings
/// * `app` - Tauri application handle
///
/// # Errors
/// The message to show, with the path of the file at fault.
#[tauri::command]
pub async fn merge_scenario(
    folder: PathBuf,
    scenario: PathBuf,
    encoding: Option<Encoding>,
    pictures: Option<Pictures>,
    locale: Locale,
    app: AppHandle,
) -> Result<MergeReport, String> {
    run(app, "Merge", move || {
        merge(&folder, &scenario, encoding, pictures, locale.into())
    })
    .await
}

/// Checks the terminals of a folder. No files are changed.
///
/// # Arguments
/// * `folder` - Path of a folder made by a split
/// * `locale` - Language of errors and findings
/// * `app` - Tauri application handle
///
/// # Errors
/// The message to show, with the path of the file at fault.
#[tauri::command]
pub async fn lint_terminals(
    folder: PathBuf,
    locale: Locale,
    app: AppHandle,
) -> Result<Vec<Finding>, String> {
    run(app, "Lint", move || check(&folder, locale.into())).await
}

/// Runs slow work on a thread where it blocks nothing else, and logs its end.
async fn run<T: Send + 'static>(
    app: AppHandle,
    name: &str,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let result = tauri::async_runtime::spawn_blocking(work)
        .await
        .unwrap_or_else(|error| Err(error.to_string()));
    match &result {
        Ok(_) => send_log_with_handle(&app, LogLevel::Info, &format!("{name} finished")),
        Err(error) => {
            send_log_with_handle(&app, LogLevel::Error, &format!("{name} failed: {error}"));
        }
    }
    result
}

/// Does the work of [`split_scenario`].
fn split(
    path: &Path,
    folder: &Path,
    encoding: Option<Encoding>,
    language: Language,
) -> Result<SplitReport, String> {
    let message = |error: FileError| error.message(language);
    files::check_new_folder(folder).map_err(message)?;
    let data = files::read(path).map_err(message)?;
    let split = scenario::split(&data, encoding.map(Into::into)).map_err(|error| {
        atque::Error::File {
            path: path.display().to_string(),
            source: Box::new(error),
        }
        .message(language)
    })?;
    files::write_folder(folder, &split.files).map_err(message)?;
    Ok(SplitReport {
        count: split.files.len(),
        warnings: messages(&split.warnings, language),
    })
}

/// Does the work of [`merge_scenario`].
fn merge(
    folder: &Path,
    path: &Path,
    encoding: Option<Encoding>,
    pictures: Option<Pictures>,
    language: Language,
) -> Result<MergeReport, String> {
    let message = |error: FileError| error.message(language);
    files::check_new_file(path, true).map_err(message)?;
    let files = files::read_folder(folder).map_err(message)?;
    let options = MergeOptions {
        encoding: encoding.map(Into::into),
        pictures: pictures.map(Into::into),
    };
    let merged = scenario::merge(&files, options).map_err(|error| error.message(language))?;
    files::write_file(path, &merged.data).map_err(message)?;
    Ok(MergeReport {
        size: merged.data.len(),
        warnings: messages(&merged.warnings, language),
    })
}

/// Does the work of [`lint_terminals`].
fn check(folder: &Path, language: Language) -> Result<Vec<Finding>, String> {
    let files = files::read_folder(folder).map_err(|error| error.message(language))?;
    let findings = lint::check(&files, None).map_err(|error| error.message(language))?;
    let findings = findings.into_iter().map(|finding| Finding {
        severity: match finding.severity() {
            Severity::Error => "error",
            Severity::Warning => "warning",
        },
        message: finding.message(language),
        path: finding.path,
        line: finding.line,
        column: finding.column,
    });
    Ok(findings.collect())
}

/// Turns warnings into messages for the user.
fn messages(warnings: &[Warning], language: Language) -> Vec<String> {
    warnings
        .iter()
        .map(|warning| warning.message(language))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use atque::Tag;
    use atque::wad::{Chunk, Level, WadFile};

    use super::*;

    /// Makes an empty folder for a test.
    fn folder(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!("atque-{name}-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        path
    }

    /// Makes a scenario with one level.
    fn scenario() -> Vec<u8> {
        let mut map_info = vec![0; 88];
        map_info[18..23].copy_from_slice(b"Level");
        let mut directory_data = vec![0; 74];
        directory_data[8..13].copy_from_slice(b"Level");
        WadFile {
            version: 4,
            data_version: 1,
            file_name: [0; 64],
            parent_checksum: 0,
            levels: vec![Level {
                index: 0,
                directory_data,
                chunks: vec![
                    Chunk::new(Tag(*b"PNTS"), vec![1, 2]),
                    Chunk::new(Tag(*b"Minf"), map_info),
                ],
            }],
        }
        .to_bytes()
        .unwrap()
    }

    #[test]
    fn unchanged_scenario_comes_back() {
        let dir = folder("unchanged");
        let (old, out, new) = (dir.join("a.sceA"), dir.join("out"), dir.join("b.sceA"));
        fs::write(&old, scenario()).unwrap();
        fs::write(&new, "replaced").unwrap();

        assert!(split(&old, &out, None, Language::English).unwrap().count > 0);
        let report = merge(&out, &new, None, None, Language::English).unwrap();
        let data = fs::read(&new).unwrap();
        assert_eq!(report.size, data.len());
        assert!(data == scenario());

        // The files of the first split may have been edited.
        assert!(
            split(&old, &out, None, Language::English)
                .unwrap_err()
                .contains("not empty")
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_merge_keeps_the_old_file() {
        let dir = folder("failed");
        let new = dir.join("b.sceA");
        fs::create_dir(dir.join("empty")).unwrap();
        fs::write(&new, "old").unwrap();
        let error = merge(&dir.join("empty"), &new, None, None, Language::Japanese).unwrap_err();
        assert!(error.ends_with("：フォルダーが空です。"), "{error}");
        assert_eq!(fs::read(&new).unwrap(), b"old");
        // Errors of the operating system and of the library are translated, too.
        let error = split(
            &dir.join("none"),
            &dir.join("out"),
            None,
            Language::Japanese,
        );
        let error = error.unwrap_err();
        assert!(error.ends_with("none：見つかりません。"), "{error}");
        fs::create_dir(dir.join("bad")).unwrap();
        fs::write(dir.join("bad/atque.toml"), "color = \"red\"").unwrap();
        let error = merge(&dir.join("bad"), &new, None, None, Language::Japanese).unwrap_err();
        assert_eq!(error, "atque.toml：不明なキーがあります。");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn findings_have_their_place() {
        let dir = folder("lint");
        fs::write(dir.join("a.term.txt"), "#TERMINAL 0\n#PCIT 1\n").unwrap();
        let findings = check(&dir, Language::Japanese).unwrap();
        fs::remove_dir_all(dir).unwrap();
        let places: Vec<_> = findings
            .iter()
            .map(|finding| (finding.path.as_str(), finding.line, finding.severity))
            .collect();
        assert_eq!(
            places,
            [("a.term.txt", 1, "error"), ("a.term.txt", 2, "error")]
        );
        assert!(findings[1].message.contains("#INFORMATION"));
    }

    #[test]
    fn frontend_names_are_known() {
        for name in ["shift-jis", "mac-roman", "utf-8"] {
            serde_json::from_value::<Encoding>(name.into()).unwrap();
        }
        for name in ["en", "ja"] {
            serde_json::from_value::<Locale>(name.into()).unwrap();
        }
        for name in ["legacy", "embed"] {
            serde_json::from_value::<Pictures>(name.into()).unwrap();
        }
    }
}
