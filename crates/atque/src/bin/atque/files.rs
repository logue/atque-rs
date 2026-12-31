//! Reads and writes scenario files and folders.
//!
//! The desktop app (`crates/app-core`) uses this file, too.
//!
use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use atque::Language;
use atque::scenario::Files;

/// A file or folder that cannot be used, and why.
#[derive(Debug)]
pub struct FileError {
    path: PathBuf,
    reason: Reason,
}

/// Reasons of a [`FileError`].
#[derive(Debug)]
enum Reason {
    /// The folder for a split has files.
    NotEmpty,
    /// The folder for a merge has no files.
    Empty,
    /// The path for a file is a folder.
    IsFolder,
    /// The file must not be replaced.
    Exists,
    /// The name of the file cannot be used in a scenario folder.
    NotUnicode,
    /// The path in the scenario leads out of the folder.
    Unsafe,
    /// The operating system reported an error.
    Io(io::Error),
}

impl Reason {
    fn at(self, path: &Path) -> FileError {
        FileError {
            path: path.to_owned(),
            reason: self,
        }
    }
}

impl FileError {
    /// Returns the path and what is wrong, as a sentence for the user.
    pub fn message(&self, language: Language) -> String {
        let path = self.path.display();
        match language {
            Language::English => {
                let reason = match &self.reason {
                    Reason::NotEmpty => "the folder is not empty",
                    Reason::Empty => "the folder is empty",
                    Reason::IsFolder => "this is a folder",
                    Reason::Exists => "the file exists; use --force to replace it",
                    Reason::NotUnicode => "the name is not valid Unicode",
                    Reason::Unsafe => "unsafe path",
                    Reason::Io(error) => return format!("{path}: {error}"),
                };
                format!("{path}: {reason}")
            }
            Language::Japanese => {
                let reason = match &self.reason {
                    Reason::NotEmpty => "フォルダーが空ではありません。",
                    Reason::Empty => "フォルダーが空です。",
                    Reason::IsFolder => "これはフォルダーです。",
                    Reason::Exists => {
                        "ファイルがすでにあります。置き換えるには--forceを付けてください。"
                    }
                    Reason::NotUnicode => "ファイル名をUnicodeとして読み取れません。",
                    Reason::Unsafe => "フォルダーの外を指すパスのため、書き出せません。",
                    Reason::Io(error) => match error.kind() {
                        io::ErrorKind::NotFound => "見つかりません。",
                        io::ErrorKind::PermissionDenied => "アクセスする権限がありません。",
                        io::ErrorKind::NotADirectory => "フォルダーではありません。",
                        io::ErrorKind::StorageFull => "ディスクの空き容量が足りません。",
                        io::ErrorKind::ReadOnlyFilesystem => "書き込みできないディスクです。",
                        _ => return format!("{path}：読み書きできませんでした（{error}）。"),
                    },
                };
                format!("{path}：{reason}")
            }
        }
    }
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message(Language::English))
    }
}

impl std::error::Error for FileError {}

/// Adds a path to an error.
fn at(path: &Path) -> impl FnOnce(io::Error) -> FileError + '_ {
    move |error| Reason::Io(error).at(path)
}

/// Hidden files, such as `.git` and `.DS_Store`, do not belong to a scenario.
fn is_hidden(name: &std::ffi::OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b".")
}

/// Reads a file.
pub fn read(path: &Path) -> Result<Vec<u8>, FileError> {
    fs::read(path).map_err(at(path))
}

/// Fails if the folder has files that a split would mix with its own.
pub fn check_new_folder(folder: &Path) -> Result<(), FileError> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        entries => entries.map_err(at(folder))?,
    };
    for entry in entries {
        if !is_hidden(&entry.map_err(at(folder))?.file_name()) {
            return Err(Reason::NotEmpty.at(folder));
        }
    }
    Ok(())
}

/// Fails if the file exists, unless it may be replaced.
pub fn check_new_file(path: &Path, replace: bool) -> Result<(), FileError> {
    if path.is_dir() {
        return Err(Reason::IsFolder.at(path));
    }
    if !replace && path.try_exists().map_err(at(path))? {
        return Err(Reason::Exists.at(path));
    }
    Ok(())
}

/// Reads all files in a folder and its subfolders, except hidden ones. Fails if
/// there are none.
pub fn read_folder(folder: &Path) -> Result<Files, FileError> {
    let mut files = Files::new();
    let root = folder;
    let mut open = vec![(root.to_owned(), String::new())];
    while let Some((folder, prefix)) = open.pop() {
        for entry in fs::read_dir(&folder).map_err(at(&folder))? {
            let entry = entry.map_err(at(&folder))?;
            let (name, path) = (entry.file_name(), entry.path());
            if is_hidden(&name) {
                continue;
            }
            let name = name.to_str().ok_or_else(|| Reason::NotUnicode.at(&path))?;
            let key = format!("{prefix}{name}");
            // The type of a link is not a folder, so links cannot form a loop.
            if entry.file_type().map_err(at(&path))?.is_dir() {
                open.push((path, format!("{key}/")));
            } else {
                files.insert(key, read(&path)?);
            }
        }
    }
    if files.is_empty() {
        return Err(Reason::Empty.at(root));
    }
    Ok(files)
}

/// Writes the files of a scenario folder.
pub fn write_folder(folder: &Path, files: &Files) -> Result<(), FileError> {
    for (name, data) in files {
        let name = Path::new(name);
        // Names come from the scenario, which may be made to escape the folder.
        if !name
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        {
            return Err(Reason::Unsafe.at(name));
        }
        let path = folder.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(at(parent))?;
        }
        fs::write(&path, data).map_err(at(&path))?;
    }
    Ok(())
}

/// Writes a file in one step, so that a failure keeps the old one.
pub fn write_file(path: &Path, data: &[u8]) -> Result<(), FileError> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(format!(".{}.tmp", std::process::id()));
    let temporary = PathBuf::from(temporary);
    fs::write(&temporary, data)
        .and_then(|()| fs::rename(&temporary, path))
        .map_err(|error| {
            // The first error is the one to report.
            let _ = fs::remove_file(&temporary);
            at(path)(error)
        })
}
