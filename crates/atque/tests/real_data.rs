//! Checks against real scenarios, which are too large for the repository.
//!
//! Set `ATQUE_TEST_DATA` to a folder; it is searched recursively and only read:
//!
//! ```sh
//! ATQUE_TEST_DATA=~/scenarios cargo test -p atque --test real_data -- --ignored --nocapture
//! ```

use std::fs;
use std::path::{Path, PathBuf};

use atque::macbinary::MacBinary;
use atque::wad::{WadFile, has_valid_checksum};

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, files);
        } else if path
            .extension()
            .is_some_and(|extension| ["sceA", "imgA", "phyA"].iter().any(|&e| extension == e))
        {
            files.push(path);
        }
    }
}

#[test]
#[ignore = "needs ATQUE_TEST_DATA"]
fn real_files_survive_reading_and_writing() {
    let folder = std::env::var_os("ATQUE_TEST_DATA").expect("ATQUE_TEST_DATA is not set");
    let mut files = Vec::new();
    collect(Path::new(&folder), &mut files);
    assert!(!files.is_empty(), "no scenario files found");

    for path in files {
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
            "{}: {} levels, checksum {}, {}",
            path.display(),
            wad.levels.len(),
            if has_valid_checksum(&data) {
                "ok"
            } else {
                "wrong"
            },
            if written == data {
                "identical"
            } else {
                "same contents"
            }
        );
    }
}
