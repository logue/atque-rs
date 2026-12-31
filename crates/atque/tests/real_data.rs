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

use atque::encoding::TextEncoding;
use atque::macbinary::MacBinary;
use atque::media::liquid_types;
use atque::resource::{Resource, ResourceFork, from_wad};
use atque::scenario::{MergeOptions, PictureMode, ScenarioFile};
use atque::terminal::GroupKind;
use atque::wad::{Level, WadFile, has_valid_checksum};
use atque::{Error, Tag};
use atque::{scenario, str_list, terminal};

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

/// Accepts the narrow frame that wide terminal pictures get.
///
/// # Returns
///
/// How many pictures got one.
fn accept_frame(old: &mut Level, new: &Level) -> usize {
    let mut count = 0;
    for (old, new) in old.chunks.iter_mut().zip(&new.chunks) {
        if old.tag == Tag(*b"PICT")
            && old.data[2..10] == [0, 0, 0, 0, 1, 10, 2, 102]
            && new.data[8..10] == [1, 51]
        {
            old.data[8..10].copy_from_slice(&[1, 51]);
            count += 1;
        }
    }
    count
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

/// Removes the original resource from a PNG file, as an editor does.
fn without_original(png: &[u8]) -> Vec<u8> {
    let Some(position) = png.windows(4).position(|tag| tag == b"aqPT") else {
        return png.to_vec();
    };
    let size = png[position - 4..position].try_into().unwrap();
    let end = position + 8 + u32::from_be_bytes(size) as usize;
    [&png[..position - 4], &png[end..]].concat()
}

#[test]
#[ignore = "needs ATQUE_TEST_DATA"]
fn real_pictures_survive_conversion() {
    for path in find(&["sceA", "imgA", "appl"]) {
        let split = scenario::split(&fs::read(&path).unwrap(), None).unwrap();
        let mut files = split.files;
        let mut count = 0;
        for (_, data) in files.iter_mut().filter(|(path, _)| path.ends_with(".png")) {
            *data = without_original(data);
            count += 1;
        }
        // New resources, made from only the PNG files, give the same pixels.
        let is_png = |path: &str| path.ends_with(".png");
        let merged = scenario::merge(&files, MergeOptions::default());
        let copy = scenario::split(&merged.unwrap().data, None).unwrap().files;
        for (name, data) in files.iter().filter(|(path, _)| is_png(path)) {
            assert!(without_original(&copy[name]) == *data, "{name}");
        }
        // The merge gives wide pictures their frame, and the next split lists them.
        let settings = |files: &scenario::Files| {
            let text = String::from_utf8(files["atque.toml"].clone()).unwrap();
            let lines = text
                .lines()
                .filter(|line| !line.starts_with("cinemascope") && !line.contains("614 pixels"));
            lines.map(str::to_owned).collect::<Vec<_>>()
        };
        assert_eq!(settings(&copy), settings(&files));

        // Embedded files stay the same, and need no option the next time.
        let embed = MergeOptions {
            pictures: Some(PictureMode::Embed),
            ..MergeOptions::default()
        };
        let embedded = scenario::merge(&files, embed).unwrap().data;
        let copy = scenario::split(&embedded, None).unwrap().files;
        for (name, data) in files.iter().filter(|(path, _)| is_png(path)) {
            assert!(without_original(&copy[name]) == *data, "{name}");
        }
        let again = scenario::merge(&copy, MergeOptions::default()).unwrap();
        assert!(again.data == embedded);
        let others = files.keys().filter(|path| path.ends_with(".pct")).count();
        println!(
            "{}: {count} converted, {others} not converted",
            path.display()
        );
    }
}

/// Reads the texts of all terminals in a `term` chunk.
fn terminal_texts(chunk: &[u8]) -> Vec<Vec<u8>> {
    let mut texts = Vec::new();
    let mut rest = chunk;
    while !rest.is_empty() {
        let field = |at: usize| usize::from(u16::from_be_bytes([rest[at], rest[at + 1]]));
        let (terminal, after) = rest.split_at(field(0));
        let mut text = terminal[10 + 12 * field(6) + 6 * field(8)..].to_vec();
        if field(2) & 1 != 0 {
            let (blocks, end) = text.as_chunks_mut::<4>();
            for block in blocks {
                block[2] ^= 0xFE;
                block[3] ^= 0xED;
            }
            for byte in end {
                *byte ^= 0xFE;
            }
        }
        texts.push(text);
        rest = after;
    }
    texts
}

#[test]
#[ignore = "needs ATQUE_TEST_DATA"]
fn real_texts_survive_conversion() {
    for path in find(&["sceA", "imgA", "appl"]) {
        let bytes = fs::read(&path).unwrap();
        let container = MacBinary::parse(&bytes).unwrap();
        let (data, fork) = container.map_or((bytes, Vec::new()), |container| {
            (container.data_fork, container.resource_fork)
        });
        let mut resources = match ResourceFork::parse(&fork) {
            Ok(fork) => fork.resources,
            Err(Error::OutOfBounds(_)) if fork.is_empty() => Vec::new(),
            Err(error) => panic!("{}: {error}", path.display()),
        };
        let mut texts = Vec::new();
        let mut lists = Vec::new();
        if let Ok(wad) = WadFile::parse(&data) {
            for level in &wad.levels {
                if let Some(chunk) = level.chunk(Tag::TERMINAL) {
                    texts.extend(terminal_texts(chunk));
                }
            }
            resources.extend(from_wad(&wad));
        }
        for resource in resources {
            match &resource.kind.0 {
                b"STR#" => lists.push((resource.id, resource.data)),
                b"TEXT" | b"text" | b"term" => texts.push(resource.data),
                _ => {}
            }
        }

        let encoding = TextEncoding::detect(texts.iter().map(Vec::as_slice));
        let mut failures = Vec::new();
        for (index, text) in texts.iter().enumerate() {
            match encoding.decode(text) {
                Ok(string) if encoding.encode(&string).as_ref() == Ok(text) => {}
                Ok(_) => failures.push(format!("text {index}: different bytes")),
                Err(error) => failures.push(format!("text {index}: {error}")),
            }
        }
        for (id, data) in &lists {
            match str_list::to_text(data, encoding) {
                Ok(text) => assert_eq!(str_list::from_text(&text, encoding).as_ref(), Ok(data)),
                Err(error) => failures.push(format!("STR# {id}: {error}")),
            }
        }
        println!(
            "{}: {} texts and {} string lists in {encoding}, {} failed",
            path.display(),
            texts.len(),
            lists.len(),
            failures.len()
        );
        if path
            .extension()
            .is_some_and(|extension| extension == "appl")
        {
            // The game itself is not a scenario. The Japanese one has a few
            // characters that only Apple's Shift_JIS has, such as 0xFE for ™.
            println!("  {}", failures.join("\n  "));
        } else {
            assert!(failures.is_empty(), "{}", failures.join("\n"));
        }
    }
}

#[test]
#[ignore = "needs ATQUE_TEST_DATA"]
fn real_terminals_survive_conversion() {
    let encoding = TextEncoding::ShiftJis;
    for path in find(&["sceA"]) {
        let bytes = fs::read(&path).unwrap();
        let container = MacBinary::parse(&bytes).unwrap();
        let data = container.map_or(bytes, |container| container.data_fork);
        let (mut levels, mut rebuilt_same) = (0, 0);
        for level in &WadFile::parse(&data).unwrap().levels {
            let Some(chunk) = level.chunk(Tag::TERMINAL) else {
                continue;
            };
            let name = format!("{}, level {}", path.display(), level.index);
            let text = terminal::to_text(chunk, encoding).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(text.incomplete.is_empty(), "{name}: {:?}", text.incomplete);

            // An unchanged text gives the original bytes.
            let same = terminal::update(chunk, &text.text, encoding).unwrap();
            assert!(same == chunk, "{name}: different bytes");

            // Without the original, the text form is still the same.
            let rebuilt = terminal::from_text(&text.text, encoding).unwrap();
            let copy = terminal::to_text(&rebuilt, encoding).unwrap();
            assert!(copy == text, "{name}: different text");
            levels += 1;
            rebuilt_same += usize::from(rebuilt == chunk);
        }
        println!(
            "{}: {levels} levels with terminals, {rebuilt_same} identical without the original",
            path.display()
        );
    }
}

#[test]
#[ignore = "needs ATQUE_TEST_DATA"]
fn real_liquids_survive_reading_and_writing() {
    for path in find(&["sceA"]) {
        let bytes = fs::read(&path).unwrap();
        let container = MacBinary::parse(&bytes).unwrap();
        let data = container.map_or(bytes, |container| container.data_fork);
        let wad = WadFile::parse(&data).unwrap();
        let copy = WadFile::parse(&wad.to_bytes().unwrap()).unwrap();
        for (level, copy) in wad.levels.iter().zip(&copy.levels) {
            let Some(chunk) = level.chunk(Tag::MEDIA) else {
                continue;
            };
            assert_eq!(copy.chunk(Tag::MEDIA), Some(chunk));
            let mut types = liquid_types(chunk).unwrap();
            types.sort();
            types.dedup();
            if types.len() > 1 {
                let names: Vec<_> = types.iter().map(ToString::to_string).collect();
                println!(
                    "{}, level {}: {}",
                    path.display(),
                    level.index,
                    names.join(" and ")
                );
            }
        }
    }
}

#[test]
#[ignore = "needs ATQUE_TEST_DATA"]
fn real_scenarios_survive_split_and_merge() {
    for path in find(&["sceA", "imgA", "appl"]) {
        let file = fs::read(&path).unwrap();
        let split =
            scenario::split(&file, None).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let merged = scenario::merge(&split.files, MergeOptions::default())
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(merged.warnings.is_empty(), "{:?}", merged.warnings);
        println!(
            "{}: {} files, {}",
            path.display(),
            split.files.len(),
            compare(&merged.data, &file)
        );
        for warning in &split.warnings {
            println!("  {warning}");
        }

        // The dates and the attributes of MacBinary files are not kept.
        let parts = |file: &[u8]| {
            let Some(container) = MacBinary::parse(file).unwrap() else {
                return (WadFile::parse(file).ok(), file.to_vec(), Vec::new());
            };
            let mut resources = ResourceFork::parse(&container.resource_fork)
                .unwrap()
                .resources;
            resources.sort_by_key(|resource| (resource.kind, resource.id));
            for resource in &mut resources {
                resource.attributes = 0;
            }
            let wad = WadFile::parse(&container.data_fork).ok();
            (wad, container.data_fork, resources)
        };
        let ((wad, data, resources), (new_wad, new_data, new_resources)) =
            (parts(&file), parts(&merged.data));
        assert!(
            new_resources == resources,
            "{}: resources differ",
            path.display()
        );
        match (wad, new_wad) {
            (Some(wad), Some(new_wad)) => {
                assert_eq!(new_wad.levels.len(), wad.levels.len());
                for (level, new_level) in wad.levels.iter().zip(&new_wad.levels) {
                    let mut level = level.clone();
                    // The files of a scenario folder have no level data; a merge
                    // adds it.
                    if level.directory_data.is_empty() {
                        level.directory_data = new_level.directory_data.clone();
                    } else {
                        // Some files have garbage after the NUL of a level name.
                        let name = level.name().unwrap();
                        let mut end = 8 + name.len();
                        // A name can end with half of a character.
                        if TextEncoding::ShiftJis.decode(name).is_err() {
                            end -= 1;
                        }
                        level.directory_data[end..].fill(0);
                    }
                    accept_frame(&mut level, new_level);
                    assert!(
                        *new_level == level,
                        "{}: level {}",
                        path.display(),
                        level.index
                    );
                }
            }
            _ => assert!(new_data == data, "{}: data differs", path.display()),
        }
    }
}

#[test]
#[ignore = "needs ATQUE_TEST_DATA"]
fn real_terminals_can_be_edited_in_place() {
    for path in find(&["sceA"]) {
        let file = fs::read(&path).unwrap();
        let mut scenario = match ScenarioFile::open(file.clone(), None) {
            Ok(scenario) => scenario,
            Err(error) => {
                println!("{}: {error}", path.display());
                continue;
            }
        };
        let parts = |file: &[u8]| match MacBinary::parse(file).unwrap() {
            Some(container) => {
                let wad = WadFile::parse(&container.data_fork).unwrap();
                (wad, container.resource_fork, file[..83].to_vec())
            }
            None => (WadFile::parse(file).unwrap(), Vec::new(), Vec::new()),
        };
        // Wide pictures get their frame, whether terminals change or not.
        let baseline = scenario.to_bytes().unwrap();
        let (mut original, original_fork, _) = parts(&file);
        let (wad, fork, header) = parts(&baseline);
        assert!(original_fork == fork);
        let pairs = original.levels.iter_mut().zip(&wad.levels);
        let frames: usize = pairs.map(|(old, new)| accept_frame(old, new)).sum();
        assert!(original.levels == wad.levels);
        assert_eq!(frames == 0, baseline == file);

        let levels = scenario.levels();
        let mut count = 0;
        for info in levels.iter().filter(|level| level.has_terminals) {
            let name = format!("{}, level {}", path.display(), info.index);
            let original = scenario.terminals(info.index).unwrap().text;
            // Adds a line to the first terminal.
            let edited = original.replacen("#ENDTERMINAL", "追加\n#ENDTERMINAL", 1);
            scenario.set_terminals(info.index, &edited).unwrap();
            assert_eq!(
                scenario.terminals(info.index).unwrap().text,
                edited,
                "{name}"
            );
            count += 1;

            // Writing takes a while, so this checks only some levels alone.
            if count % 20 == 1 {
                let (new_wad, new_fork, new_header) = parts(&scenario.to_bytes().unwrap());
                assert!(new_fork == fork && new_header == header, "{name}");
                assert_eq!(new_wad.levels.len(), wad.levels.len());
                for (old, new) in wad.levels.iter().zip(&new_wad.levels) {
                    let mut old = old.clone();
                    if old.index == info.index && old.chunk(Tag::MAP_INFO).is_some() {
                        let position = |level: &Level| {
                            let mut chunks = level.chunks.iter();
                            chunks.position(|chunk| chunk.tag == Tag::TERMINAL).unwrap()
                        };
                        let (from, to) = (position(new), position(&old));
                        assert!(old.chunks[to] != new.chunks[from], "{name}");
                        old.chunks[to] = new.chunks[from].clone();
                    }
                    assert!(old == *new, "{name}: entry {} differs", new.index);
                }
            }
            scenario.set_terminals(info.index, &original).unwrap();
            assert!(!scenario.is_changed(), "{name}");
        }
        assert!(scenario.to_bytes().unwrap() == baseline);
        println!(
            "{}: {count} of {} levels edited, {frames} new frames",
            path.display(),
            levels.len()
        );
    }
}

#[test]
#[ignore = "needs ATQUE_TEST_DATA"]
fn real_terminals_can_be_shown() {
    for path in find(&["sceA"]) {
        let Ok(scenario) = ScenarioFile::open(fs::read(&path).unwrap(), None) else {
            continue;
        };
        // Files of a scenario folder have their pictures elsewhere.
        if scenario.levels().len() == 1 {
            continue;
        }
        let (mut lines, mut compared, mut pictures) = (0, 0, BTreeMap::new());
        for info in scenario.levels() {
            let name = format!("{}, level {}", path.display(), info.index);
            let text = scenario.terminals(info.index).unwrap().text;
            let terminals = scenario.terminal_layout(info.index).unwrap();
            let counts: Vec<_> = terminals.iter().map(|one| one.groups.len()).collect();
            let starts = terminal::group_lines(&text);
            let starts: Vec<_> = starts.iter().map(Vec::len).collect();
            assert_eq!(starts, counts, "{name}");
            // The lines have all characters of the text, apart from the codes.
            let mut shown = String::new();
            for (terminal, number) in terminals.iter().zip(0..) {
                for group in &terminal.groups {
                    lines += group.lines.len();
                    let runs = group.lines.iter().flatten();
                    shown.extend(runs.map(|run| run.text.as_str()));
                    if let (GroupKind::Picture | GroupKind::Logon | GroupKind::Logoff, Some(id)) =
                        (group.kind, group.argument)
                    {
                        let place = format!("level {} terminal {number}", info.index);
                        pictures.entry(id).or_insert(place);
                    }
                }
            }
            let body: String = text
                .lines()
                .filter(|line| !line.starts_with(';') && !line.starts_with('#'))
                .collect();
            let mut plain = String::new();
            let mut rest = body.as_str();
            while let Some(first) = rest.chars().next() {
                let mut code = rest.chars().skip(1);
                let length = match (first, code.next(), code.next()) {
                    ('$', Some('C'), Some('0'..='7')) => 3,
                    ('$', Some('B' | 'b' | 'I' | 'i' | 'U' | 'u'), _) => 2,
                    _ => {
                        plain.push(first);
                        first.len_utf8()
                    }
                };
                rest = &rest[length..];
            }
            // Lines such as #INFOMATION are text, but the filter drops them.
            if !shown.contains('#') && !shown.contains(';') {
                assert!(shown == plain, "{name}");
                compared += 1;
            }
        }
        let mut wide = 0;
        for (id, place) in &pictures {
            match scenario.picture(*id) {
                Ok(Some(image)) => {
                    assert!(image.width > 0 && !image.data.is_empty());
                    wide += usize::from(image.width == 614);
                }
                Ok(None) => println!("  no picture {id} ({place})"),
                Err(error) => println!("  picture {id} ({place}): {error}"),
            }
        }
        println!(
            "{}: {lines} lines and {} pictures shown, {wide} with 614 pixels; \
             text of {compared} levels compared",
            path.display(),
            pictures.len()
        );
    }
}
