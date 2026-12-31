//! Runs the `atque` command on a small scenario.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use atque::Tag;
use atque::encoding::TextEncoding;
use atque::terminal;
use atque::wad::{Chunk, Level, WadFile};

/// Makes an empty folder for a test.
fn folder(name: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if path.exists() {
        fs::remove_dir_all(&path).unwrap();
    }
    fs::create_dir_all(&path).unwrap();
    path
}

/// Makes a scenario with one level, which has a Japanese terminal.
fn scenario() -> Vec<u8> {
    let mut map_info = vec![0; 88];
    map_info[18..23].copy_from_slice(b"Level");
    let mut directory_data = vec![0; 74];
    directory_data[8..13].copy_from_slice(b"Level");
    let text = ";\n#TERMINAL 0\n#INFORMATION\n接続中\n#ENDTERMINAL 0\n";
    let term = terminal::from_text(text, TextEncoding::ShiftJis).unwrap();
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
                Chunk::new(Tag(*b"term"), term),
            ],
        }],
    }
    .to_bytes()
    .unwrap()
}

fn atque(folder: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_atque"))
        .current_dir(folder)
        .args(arguments)
        .output()
        .unwrap()
}

#[track_caller]
fn succeeds(output: &Output) {
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{message}");
}

#[track_caller]
fn fails(output: &Output, message: &str) {
    let error = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{error}");
    assert!(error.contains(message), "{error}");
}

#[test]
fn unchanged_scenario_comes_back() {
    let dir = folder("cli-unchanged");
    fs::write(dir.join("in.sceA"), scenario()).unwrap();
    // Hidden files do not matter, neither for the split nor for the merge.
    fs::create_dir_all(dir.join("out/.git")).unwrap();
    fs::write(dir.join("out/.git/config"), "x").unwrap();

    succeeds(&atque(&dir, &["split", "in.sceA", "out"]));
    succeeds(&atque(&dir, &["merge", "out", "new.sceA"]));
    assert!(fs::read(dir.join("new.sceA")).unwrap() == scenario());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 3, "no temporary file");
}

#[test]
fn edited_text_is_merged() {
    let dir = folder("cli-edited");
    fs::write(dir.join("in.sceA"), scenario()).unwrap();
    succeeds(&atque(&dir, &["split", "in.sceA", "out"]));
    let path = dir.join("out/00 Level/Level.term.txt");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("接続中", "切断")).unwrap();
    succeeds(&atque(&dir, &["merge", "out", "new.sceA"]));

    let wad = WadFile::parse(&fs::read(dir.join("new.sceA")).unwrap()).unwrap();
    let term = wad.levels[0].chunk(Tag(*b"term")).unwrap();
    let text = terminal::to_text(term, TextEncoding::ShiftJis).unwrap();
    assert!(format!("{text:?}").contains("切断"));

    fs::write(&path, "😀").unwrap();
    fails(
        &atque(&dir, &["merge", "out", "bad.sceA"]),
        "Level.term.txt",
    );
    assert!(!dir.join("bad.sceA").exists());
}

#[test]
fn existing_files_are_safe() {
    let dir = folder("cli-existing");
    fs::write(dir.join("in.sceA"), scenario()).unwrap();
    succeeds(&atque(&dir, &["split", "in.sceA", "out"]));
    fails(&atque(&dir, &["split", "in.sceA", "out"]), "not empty");

    fs::write(dir.join("old.sceA"), "old").unwrap();
    fails(&atque(&dir, &["merge", "out", "old.sceA"]), "--force");
    assert_eq!(fs::read(dir.join("old.sceA")).unwrap(), b"old");
    succeeds(&atque(&dir, &["merge", "out", "old.sceA", "--force"]));
    assert!(fs::read(dir.join("old.sceA")).unwrap() == scenario());
    fails(&atque(&dir, &["merge", "out", "out", "--force"]), "folder");
}

#[test]
fn missing_input_is_an_error() {
    let dir = folder("cli-missing");
    fails(&atque(&dir, &["split", "none.sceA", "out"]), "none.sceA");
    assert!(!dir.join("out").exists());
    fails(&atque(&dir, &["merge", "none", "new.sceA"]), "none");
}

#[test]
fn terminals_are_checked() {
    let dir = folder("cli-lint");
    fs::write(dir.join("in.sceA"), scenario()).unwrap();
    succeeds(&atque(&dir, &["split", "in.sceA", "out"]));
    let output = atque(&dir, &["lint", "out"]);
    succeeds(&output);
    assert_eq!(output.stdout, b"0 errors, 0 warnings\n");

    let path = dir.join("out/00 Level/Level.term.txt");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("接続中", "#INFOMATION")).unwrap();
    for argument in ["out", "out/00 Level/Level.term.txt"] {
        let output = atque(&dir, &["lint", argument]);
        succeeds(&output);
        let text = String::from_utf8(output.stdout).unwrap().replace('\\', "/");
        assert!(
            text.starts_with("out/00 Level/Level.term.txt:4:1: warning: #INFOMATION"),
            "{text}"
        );
    }

    fs::write(&path, text.replace("接続中", "😀")).unwrap();
    fails(&atque(&dir, &["lint", "out"]), "1 errors, 0 warnings");
    fails(&atque(&dir, &["lint", "none"]), "none");
}
