//! Tauri Command Handlers
//!
//! This module contains all Tauri commands that can be invoked from the frontend.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use atque::Language;
use atque::encoding::TextEncoding;
use atque::lint::{self, Severity};
use atque::scenario::{self, ImageFormat, MergeOptions, PictureMode, ScenarioFile, Warning};
use atque::terminal::{self, GroupLayout, Placement};
use atque_desktop_lib::{LogLevel, send_log_with_handle};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::files::{self, FileError};
use crate::settings::{self, Colors, LoadedColors, TerminalColors};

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

impl Encoding {
    /// Returns the name that the frontend uses.
    fn name(encoding: TextEncoding) -> &'static str {
        match encoding {
            TextEncoding::MacRoman => "mac-roman",
            TextEncoding::Utf8 => "utf-8",
            _ => "shift-jis",
        }
    }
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

/// A note about data that needs attention.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    /// Number of the level, or `None` for the whole scenario
    level: Option<i16>,
    /// Name of the level
    level_name: Option<String>,
    /// Path in the folder of the level, or in the scenario folder without one;
    /// `None` for the level as a whole
    file: Option<String>,
    /// What the user should know
    message: String,
}

/// What a split wrote.
#[derive(Debug, Serialize)]
pub struct SplitReport {
    /// Number of files
    count: usize,
    /// Notes about data that needs attention
    warnings: Vec<Notice>,
}

/// What a merge wrote.
#[derive(Debug, Serialize)]
pub struct MergeReport {
    /// Size of the scenario file in bytes
    size: usize,
    /// Notes about data that needs attention
    warnings: Vec<Notice>,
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

/// The scenario whose terminals are being edited.
#[derive(Default)]
pub struct Editor(Mutex<Option<ScenarioFile>>);

impl Editor {
    /// Gives access to the scenario, which is only changed in whole steps.
    fn lock(&self) -> MutexGuard<'_, Option<ScenarioFile>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A scenario opened for editing.
#[derive(Debug, Serialize)]
pub struct OpenedScenario {
    /// Encoding of its text
    encoding: &'static str,
    /// Message about the encoding, if it needs attention
    warning: Option<String>,
    /// Its levels
    levels: Vec<LevelEntry>,
}

/// A level of an [`OpenedScenario`].
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelEntry {
    /// Number of the level
    index: i16,
    /// Name in the level selection
    name: String,
    /// Whether it has terminals
    has_terminals: bool,
}

/// Terminals of a level as text.
#[derive(Debug, Serialize)]
pub struct LevelText {
    /// Text to edit
    text: String,
    /// Numbers of the terminals that lose something when they are edited
    incomplete: Vec<usize>,
}

/// New terminals of a level.
#[derive(Debug, Deserialize)]
pub struct LevelEdit {
    /// Number of the level
    level: i16,
    /// Edited text
    text: String,
}

/// What the text of a level shows, and its mistakes.
#[derive(Debug, Serialize)]
pub struct Preview {
    /// Problems in the text
    findings: Vec<Finding>,
    /// Groups of all terminals, or `None` if the text has mistakes
    groups: Option<Vec<Group>>,
}

/// A group of a terminal.
#[derive(Debug, Serialize)]
pub struct Group {
    /// Line where it starts, counted from 1
    line: usize,
    /// Number of the terminal
    terminal: usize,
    /// Name of the type, such as `PICT`
    kind: &'static str,
    /// Number after the name
    argument: Option<i16>,
    /// Place of the picture: `left`, `right` or `center`
    placement: &'static str,
    /// Wrapped lines with parts of the same style
    lines: Vec<Vec<Run>>,
}

/// Characters with the same style.
#[derive(Debug, Serialize)]
pub struct Run {
    /// The characters
    text: String,
    /// Bold
    bold: bool,
    /// Italic
    italic: bool,
    /// Underlined
    underline: bool,
    /// Number of the color
    color: i16,
}

/// A picture to show.
#[derive(Debug, Serialize)]
pub struct Picture {
    /// Data URL of the image
    url: String,
    /// Width in pixels
    width: usize,
    /// Height in pixels
    height: usize,
    /// Whether it is drawn beyond its frame
    cinemascope: bool,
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

/// Opens a scenario to edit its terminals. It replaces the one opened before.
///
/// # Arguments
/// * `scenario` - Path of the scenario file
/// * `encoding` - Encoding of its text, or `None` to detect it
/// * `locale` - Language of errors and warnings
/// * `app` - Tauri application handle
///
/// # Errors
/// The message to show. The scenario opened before stays open then.
#[tauri::command]
pub async fn open_terminals(
    scenario: PathBuf,
    encoding: Option<Encoding>,
    locale: Locale,
    app: AppHandle,
) -> Result<OpenedScenario, String> {
    edit(app, move |editor| {
        open(editor, &scenario, encoding, locale.into())
    })
    .await
}

/// Returns the terminals of a level of the opened scenario.
///
/// # Arguments
/// * `level` - Number of the level
/// * `locale` - Language of errors
/// * `app` - Tauri application handle
///
/// # Errors
/// The message to show, for example if the encoding is wrong.
#[tauri::command]
pub async fn read_terminals(
    level: i16,
    locale: Locale,
    app: AppHandle,
) -> Result<LevelText, String> {
    edit(app, move |editor| {
        with_scenario(editor, |scenario| {
            let text = scenario
                .terminals(level)
                .map_err(|error| error.message(locale.into()))?;
            Ok(LevelText {
                text: text.text,
                incomplete: text.incomplete,
            })
        })
    })
    .await
}

/// Checks a text and returns what it shows. Nothing is stored.
///
/// # Arguments
/// * `text` - Terminals of a level
/// * `locale` - Language of the findings
/// * `app` - Tauri application handle
///
/// # Errors
/// The message to show if no scenario is open.
#[tauri::command]
pub async fn preview_terminals(
    text: String,
    locale: Locale,
    app: AppHandle,
) -> Result<Preview, String> {
    edit(app, move |editor| {
        let encoding = with_scenario(editor, |scenario| Ok(scenario.encoding()))?;
        Ok(preview(&text, encoding, locale.into()))
    })
    .await
}

/// Returns a picture of the opened scenario.
///
/// # Arguments
/// * `id` - Number of the picture
/// * `locale` - Language of errors
/// * `app` - Tauri application handle
///
/// # Returns
/// `None` if the scenario does not have the picture
///
/// # Errors
/// The message to show if the picture cannot be converted.
#[tauri::command]
pub async fn terminal_picture(
    id: i16,
    locale: Locale,
    app: AppHandle,
) -> Result<Option<Picture>, String> {
    edit(app, move |editor| {
        let image = with_scenario(editor, |scenario| {
            scenario
                .picture(id)
                .map_err(|error| error.message(locale.into()))
        })?;
        Ok(image.map(|image| {
            let format = match image.format {
                ImageFormat::Png => "png",
                ImageFormat::Jpeg => "jpeg",
            };
            let data = BASE64_STANDARD.encode(&image.data);
            Picture {
                url: format!("data:image/{format};base64,{data}"),
                width: image.width,
                height: image.height,
                cinemascope: image.cinemascope,
            }
        }))
    })
    .await
}

/// Writes the opened scenario with new terminals.
///
/// An existing file is replaced: the save dialog has already asked about it.
///
/// # Arguments
/// * `scenario` - Path of the scenario file to write
/// * `edits` - Every level that was edited since the scenario was opened
/// * `locale` - Language of errors
/// * `app` - Tauri application handle
///
/// # Returns
/// The size of the file in bytes
///
/// # Errors
/// The message to show, with the level or file at fault. An existing file stays
/// as it was.
#[tauri::command]
pub async fn save_terminals(
    scenario: PathBuf,
    edits: Vec<LevelEdit>,
    locale: Locale,
    app: AppHandle,
) -> Result<usize, String> {
    let handle = app.clone();
    run(app, "Save", move || {
        save(
            handle.state::<Editor>().inner(),
            &scenario,
            &edits,
            locale.into(),
        )
    })
    .await
}

/// Returns the text colors of the settings file and those to choose from.
///
/// # Arguments
/// * `locale` - Language of the error
/// * `app` - Tauri application handle
///
/// # Errors
/// The message to show if the system has no folder for settings. A file that
/// cannot be read is reported in the result instead, with the default colors.
#[tauri::command]
pub async fn load_terminal_colors(locale: Locale, app: AppHandle) -> Result<LoadedColors, String> {
    let path = settings_path(&app)?;
    blocking(move || Ok(settings::load(&path, locale.into()))).await
}

/// Stores the text colors in the settings file.
///
/// # Arguments
/// * `colors` - Colors to store
/// * `locale` - Language of errors
/// * `app` - Tauri application handle
///
/// # Errors
/// The message to show if the file cannot be written.
#[tauri::command]
pub async fn save_terminal_colors(
    colors: TerminalColors,
    locale: Locale,
    app: AppHandle,
) -> Result<(), String> {
    let path = settings_path(&app)?;
    blocking(move || settings::save(&path, colors, locale.into())).await
}

/// Replaces the colors that an MML file sets. Nothing is stored.
///
/// # Arguments
/// * `path` - Path of the MML file
/// * `colors` - Colors for those that the file does not set
/// * `locale` - Language of errors
///
/// # Returns
/// `None` if the file sets no text color
///
/// # Errors
/// The message to show if the file cannot be read.
#[tauri::command]
pub async fn import_terminal_colors(
    path: PathBuf,
    colors: Colors,
    locale: Locale,
) -> Result<Option<Colors>, String> {
    blocking(move || settings::import(&path, &colors, locale.into())).await
}

/// Returns the path of the settings file.
fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    let folder = app.path().app_config_dir();
    Ok(folder
        .map_err(|error| error.to_string())?
        .join(settings::FILE))
}

/// Runs work on a thread where it blocks nothing else.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .unwrap_or_else(|error| Err(error.to_string()))
}

/// Runs work on the edited scenario on a thread where it blocks nothing else.
/// Unlike [`run`], this does not log anything, as it happens while typing.
async fn edit<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&Editor) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    blocking(move || work(app.state::<Editor>().inner())).await
}

/// Runs slow work on a thread where it blocks nothing else, and logs its end.
async fn run<T: Send + 'static>(
    app: AppHandle,
    name: &str,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let result = blocking(work).await;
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
        warnings: notices(&split.warnings, language),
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
        warnings: notices(&merged.warnings, language),
    })
}

/// Does the work of [`lint_terminals`].
fn check(folder: &Path, language: Language) -> Result<Vec<Finding>, String> {
    let files = files::read_folder(folder).map_err(|error| error.message(language))?;
    let found = lint::check(&files, None).map_err(|error| error.message(language))?;
    Ok(findings(found, language))
}

/// Turns findings into those for the frontend.
fn findings(findings: Vec<lint::Finding>, language: Language) -> Vec<Finding> {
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
    findings.collect()
}

/// Does the work of [`open_terminals`].
fn open(
    editor: &Editor,
    path: &Path,
    encoding: Option<Encoding>,
    language: Language,
) -> Result<OpenedScenario, String> {
    let data = files::read(path).map_err(|error| error.message(language))?;
    let scenario = ScenarioFile::open(data, encoding.map(Into::into)).map_err(|error| {
        atque::Error::File {
            path: path.display().to_string(),
            source: Box::new(error),
        }
        .message(language)
    })?;
    let levels = scenario.levels().into_iter().map(|level| LevelEntry {
        index: level.index,
        name: level.name,
        has_terminals: level.has_terminals,
    });
    let opened = OpenedScenario {
        encoding: Encoding::name(scenario.encoding()),
        warning: scenario.warning().map(|warning| warning.message(language)),
        levels: levels.collect(),
    };
    *editor.lock() = Some(scenario);
    Ok(opened)
}

/// Does something with the opened scenario.
fn with_scenario<T>(
    editor: &Editor,
    work: impl FnOnce(&mut ScenarioFile) -> Result<T, String>,
) -> Result<T, String> {
    // The frontend offers nothing that needs a scenario before it opens one.
    work(editor.lock().as_mut().ok_or("no scenario is open")?)
}

/// Does the work of [`preview_terminals`].
fn preview(text: &str, encoding: TextEncoding, language: Language) -> Preview {
    let layout =
        terminal::from_text(text, encoding).and_then(|chunk| terminal::layout(&chunk, encoding));
    let groups = layout.ok().map(|terminals| {
        let lines = terminal::group_lines(text);
        let terminals = terminals.into_iter().zip(lines).enumerate();
        terminals
            .flat_map(|(number, (terminal, lines))| {
                let groups = terminal.groups.into_iter().zip(lines);
                groups.map(move |(layout, line)| group(layout, line, number))
            })
            .collect()
    });
    Preview {
        findings: findings(lint::check_text(text, encoding), language),
        groups,
    }
}

/// Turns a group into one for the frontend.
fn group(layout: GroupLayout, line: usize, terminal: usize) -> Group {
    let runs = |runs: Vec<terminal::TextRun>| {
        runs.into_iter()
            .map(|run| Run {
                text: run.text,
                bold: run.bold,
                italic: run.italic,
                underline: run.underline,
                color: run.color,
            })
            .collect()
    };
    Group {
        line,
        terminal,
        kind: layout.kind.name(),
        argument: layout.argument,
        placement: match layout.placement {
            Placement::Left => "left",
            Placement::Right => "right",
            Placement::Center => "center",
        },
        lines: layout.lines.into_iter().map(runs).collect(),
    }
}

/// Does the work of [`save_terminals`].
fn save(
    editor: &Editor,
    path: &Path,
    edits: &[LevelEdit],
    language: Language,
) -> Result<usize, String> {
    let message = |error: FileError| error.message(language);
    files::check_new_file(path, true).map_err(message)?;
    let data = with_scenario(editor, |scenario| {
        for edit in edits {
            scenario
                .set_terminals(edit.level, &edit.text)
                .map_err(|error| {
                    let mut levels = scenario.levels().into_iter();
                    let name = levels
                        .find(|level| level.index == edit.level)
                        .map_or_else(String::new, |level| format!(" {}", level.name));
                    atque::Error::File {
                        path: format!("{}{name}", edit.level),
                        source: Box::new(error),
                    }
                    .message(language)
                })?;
        }
        scenario.to_bytes().map_err(|error| error.message(language))
    })?;
    files::write_file(path, &data).map_err(message)?;
    Ok(data.len())
}

/// Turns warnings into those for the frontend.
fn notices(warnings: &[Warning], language: Language) -> Vec<Notice> {
    warnings
        .iter()
        .map(|warning| {
            let place = warning.place();
            Notice {
                level: place.level,
                level_name: place.level_name.map(str::to_owned),
                file: place.file.map(str::to_owned),
                message: warning.kind.message(language),
            }
        })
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
    fn terminals_are_edited_in_the_scenario_file() {
        let dir = folder("edit");
        let (old, new) = (dir.join("a.sceA"), dir.join("b.sceA"));
        fs::write(&old, scenario()).unwrap();
        fs::write(&new, "old").unwrap();
        let editor = Editor::default();
        let edit = |text: &str| {
            [LevelEdit {
                level: 0,
                text: text.to_owned(),
            }]
        };
        assert!(save(&editor, &new, &[], Language::English).is_err());

        let opened = open(&editor, &old, None, Language::Japanese).unwrap();
        assert_eq!(opened.encoding, "shift-jis");
        assert_eq!(opened.levels[0].name, "Level");
        assert!(!opened.levels[0].has_terminals);

        let text = "#TERMINAL 0\n#INFORMATION\n接続中\n#ENDTERMINAL 0\n";
        let error = save(
            &editor,
            &new,
            &edit(&text.replace("接", "😀")),
            Language::Japanese,
        );
        assert!(error.unwrap_err().starts_with("0 Level：3行目"));
        assert_eq!(fs::read(&new).unwrap(), b"old");

        let size = save(&editor, &new, &edit(text), Language::Japanese).unwrap();
        assert_eq!(size, fs::read(&new).unwrap().len());
        assert!(fs::read(&old).unwrap() == scenario());
        let opened = open(&editor, &new, None, Language::Japanese).unwrap();
        assert!(opened.levels[0].has_terminals);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn previews_show_groups_or_mistakes() {
        let text = "#TERMINAL 0\n#LOGON 1\na\n#PICT 7 RIGHT\n$Bb\n#ENDTERMINAL 0\n";
        let shown = preview(text, TextEncoding::ShiftJis, Language::English);
        assert!(shown.findings.is_empty());
        let groups = shown.groups.unwrap();
        let places: Vec<_> = groups
            .iter()
            .map(|group| (group.line, group.kind, group.argument, group.placement))
            .collect();
        assert_eq!(
            places,
            [(1, "LOGON", Some(1), "left"), (4, "PICT", Some(7), "right")]
        );
        assert!(groups[1].lines[0][0].bold);

        let broken = preview("#TERMINAL 0\n", TextEncoding::ShiftJis, Language::English);
        assert!(broken.groups.is_none());
        assert_eq!(broken.findings[0].severity, "error");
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
