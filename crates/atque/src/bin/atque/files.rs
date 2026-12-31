//! Reads and writes scenario files and folders.
//!
//! The desktop app (`crates/app-core`) uses this file, too.
//!
//! Errors are messages for the user, with the path.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use atque::scenario::Files;

/// Adds a path to an error.
fn at(path: &Path) -> impl FnOnce(io::Error) -> String + '_ {
    move |error| format!("{}: {error}", path.display())
}

/// Hidden files, such as `.git` and `.DS_Store`, do not belong to a scenario.
fn is_hidden(name: &std::ffi::OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b".")
}

/// Reads a file.
pub fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(at(path))
}

/// Fails if the folder has files that a split would mix with its own.
pub fn check_new_folder(folder: &Path) -> Result<(), String> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        entries => entries.map_err(at(folder))?,
    };
    for entry in entries {
        if !is_hidden(&entry.map_err(at(folder))?.file_name()) {
            return Err(format!("{}: the folder is not empty", folder.display()));
        }
    }
    Ok(())
}

/// Fails if the file exists, unless it may be replaced.
pub fn check_new_file(path: &Path, replace: bool) -> Result<(), String> {
    if path.is_dir() {
        return Err(format!("{}: this is a folder", path.display()));
    }
    if !replace && path.try_exists().map_err(at(path))? {
        let path = path.display();
        return Err(format!(
            "{path}: the file exists; use --force to replace it"
        ));
    }
    Ok(())
}

/// Reads all files in a folder and its subfolders, except hidden ones.
pub fn read_folder(folder: &Path) -> Result<Files, String> {
    let mut files = Files::new();
    let mut open = vec![(folder.to_owned(), String::new())];
    while let Some((folder, prefix)) = open.pop() {
        for entry in fs::read_dir(&folder).map_err(at(&folder))? {
            let entry = entry.map_err(at(&folder))?;
            let (name, path) = (entry.file_name(), entry.path());
            if is_hidden(&name) {
                continue;
            }
            let name = name
                .to_str()
                .ok_or_else(|| format!("{}: the name is not valid Unicode", path.display()))?;
            let key = format!("{prefix}{name}");
            // The type of a link is not a folder, so links cannot form a loop.
            if entry.file_type().map_err(at(&path))?.is_dir() {
                open.push((path, format!("{key}/")));
            } else {
                files.insert(key, read(&path)?);
            }
        }
    }
    Ok(files)
}

/// Writes the files of a scenario folder.
pub fn write_folder(folder: &Path, files: &Files) -> Result<(), String> {
    for (name, data) in files {
        let name = Path::new(name);
        // Names come from the scenario, which may be made to escape the folder.
        if !name
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        {
            return Err(format!("{}: unsafe path", name.display()));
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
pub fn write_file(path: &Path, data: &[u8]) -> Result<(), String> {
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
