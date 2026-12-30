//! Checks against real scenarios, which are too large for the repository.
//!
//! Set `ATQUE_TEST_DATA` to a folder; it is searched recursively and only read:
//!
//! ```sh
//! ATQUE_TEST_DATA=~/scenarios cargo test -p atque --test real_data -- --ignored --nocapture
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use atque::macbinary::MacBinary;
use atque::resource::{Resource, ResourceFork, from_wad};
use atque::wad::{WadFile, has_valid_checksum};

fn collect(folder: &Path, extensions: &[&str], files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, extensions, files);
        } else if path
            .extension()
            .is_some_and(|extension| extensions.iter().any(|&e| extension == e))
        {
            files.push(path);
        }
    }
}

/// Finds the test files with one of the extensions.
fn find(extensions: &[&str]) -> Vec<PathBuf> {
    let folder = std::env::var_os("ATQUE_TEST_DATA").expect("ATQUE_TEST_DATA is not set");
    let mut files = Vec::new();
    collect(Path::new(&folder), extensions, &mut files);
    assert!(!files.is_empty(), "no scenario files found");
    files
}

/// Counts the resources of each type, such as `PICT 16, clut 7`.
fn summary(resources: &[Resource]) -> String {
    let mut counts = BTreeMap::new();
    for resource in resources {
        *counts.entry(resource.kind).or_insert(0) += 1;
    }
    let counts: Vec<_> = counts
        .iter()
        .map(|(kind, count)| format!("{} {count}", kind.0.escape_ascii()))
        .collect();
    counts.join(", ")
}

/// Describes how a written file compares to the original.
fn compare(written: &[u8], original: &[u8]) -> &'static str {
    if written == original {
        "identical"
    } else {
        "same contents"
    }
}

#[test]
#[ignore = "needs ATQUE_TEST_DATA"]
fn real_files_survive_reading_and_writing() {
    for path in find(&["sceA", "imgA", "phyA"]) {
        let bytes = fs::read(&path).unwrap();
        let container = MacBinary::parse(&bytes).unwrap();
        if let Some(container) = &container {
            let copy = MacBinary::parse(&container.to_bytes().unwrap()).unwrap();
            assert_eq!(copy.as_ref(), Some(container), "{}", path.display());
        }
        let data = container.map_or(bytes, |container| container.data_fork);

        let wad = WadFile::parse(&data).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let written = wad.to_bytes().unwrap();
        assert_eq!(WadFile::parse(&written).as_ref(), Ok(&wad));
        assert!(has_valid_checksum(&written));
        println!(
            "{}: {} entries, {}; resources: {}",
            path.display(),
            wad.levels.len(),
            compare(&written, &data),
            summary(&from_wad(&wad))
        );
    }
}

#[test]
#[ignore = "needs ATQUE_TEST_DATA"]
fn real_resource_forks_survive_reading_and_writing() {
    for path in find(&["sceA", "imgA", "appl"]) {
        let Some(container) = MacBinary::parse(&fs::read(&path).unwrap()).unwrap() else {
            continue;
        };
        let fork = ResourceFork::parse(&container.resource_fork)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let written = fork.to_bytes().unwrap();
        assert_eq!(ResourceFork::parse(&written).as_ref(), Ok(&fork));
        println!(
            "{}: fork {}; resources: {}",
            path.display(),
            compare(&written, &container.resource_fork),
            summary(&fork.resources)
        );
    }
}
