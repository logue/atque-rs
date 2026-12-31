use super::*;
use crate::macbinary::MacBinary;
use crate::resource::{Resource, ResourceFork};
use crate::wad::{Chunk, Level, WadFile};
use crate::{Tag, terminal};
use TextEncoding::{MacRoman, ShiftJis};

fn sjis(text: &str) -> Vec<u8> {
    ShiftJis.encode(text).unwrap()
}

/// Writes a chunk with one script after another.
fn scripts(scripts: &[(&str, &str)]) -> Vec<u8> {
    let mut chunk = (scripts.len() as u16).to_be_bytes().to_vec();
    for (name, data) in scripts {
        let mut header = [0; 74];
        header[4..4 + name.len()].copy_from_slice(name.as_bytes());
        header[70..].copy_from_slice(&(data.len() as u32).to_be_bytes());
        chunk.extend(header);
        chunk.extend(data.as_bytes());
    }
    chunk
}

/// Makes a level that has everything that can become a file.
fn level(index: i16, name: &str, selection_name: &str) -> Level {
    let mut map_info = vec![0; 88];
    map_info[7] = 4;
    map_info[87] = 1;
    map_info[18..18 + name.len()].copy_from_slice(name.as_bytes());
    let mut directory_data = vec![0, 4, 0, 0, 0, 0, 0, 1];
    directory_data.extend(sjis(selection_name));
    directory_data.resize(74, 0);

    // Lava and goo.
    let mut liquids = vec![0xFF; 64];
    liquids[..2].copy_from_slice(&[0, 1]);
    liquids[32..34].copy_from_slice(&[0, 2]);
    let text = ";\n#TERMINAL 0\n#INFORMATION\n接続中\n#ENDTERMINAL 0\n\
                ;\n#TERMINAL 1\n#INFORMATION\n#ENDTERMINAL 1\n";
    let mut term = terminal::from_text(text, ShiftJis).unwrap();
    term[2] = 0x5A; // Flags that the game ignores, as in real files.
    let chunks: [(&[u8; 4], Vec<u8>); 13] = [
        (b"PNTS", vec![1, 2]),
        (b"Minf", map_info),
        (b"medi", liquids),
        (b"term", term),
        (b"MNpx", vec![1]),
        (b"FXpx", vec![2]),
        (b"PRpx", vec![3]),
        (b"PXpx", vec![4]),
        (b"WPpx", vec![5]),
        (b"ShPa", vec![6]),
        (b"LUAS", scripts(&[("b", "print(1)"), ("A", "print(2)")])),
        (b"MMLS", scripts(&[("map: 1", "<marathon/>")])),
        (b"xyz ", vec![7]),
    ];
    Level {
        index,
        directory_data,
        chunks: chunks
            .into_iter()
            .map(|(tag, data)| Chunk::new(Tag(*tag), data))
            .collect(),
    }
}

fn resource(kind: &[u8; 4], id: i16, name: Option<&str>, data: &[u8]) -> Resource {
    Resource {
        kind: Tag(*kind),
        id,
        name: name.map(sjis),
        attributes: 0,
        data: data.to_vec(),
    }
}

fn wad(levels: Vec<Level>) -> WadFile {
    let mut wad = WadFile {
        levels,
        ..WadFile::default()
    };
    wad.file_name[..4].copy_from_slice(b"Test");
    wad
}

/// A scenario with its resources in a resource fork.
fn mac_scenario() -> Vec<u8> {
    let fork = ResourceFork {
        attributes: 0,
        resources: vec![
            resource(b"PICT", 1600, Some("\u{7F}題"), &[0, 0, 1]),
            resource(b"STR#", 128, None, b"\x00\x01\x02OK"),
            resource(b"STR#", 129, None, b"\x00\x01\x02\xFFx"),
            resource(b"TEXT", -12, None, &sjis("<x>\r日本</x>")),
            resource(
                b"clut",
                1600,
                None,
                &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 2, 3, 3],
            ),
            resource(b"term", 1001, None, &sjis("#LOGON\r日本\r")),
            resource(b"text", 5, None, b"a"),
        ],
    };
    MacBinary {
        name: b"Test".to_vec(),
        file_type: *b"sce2",
        creator: *b"26.\xB0",
        finder_flags: 0,
        created: 0,
        modified: 0,
        data_fork: wad(vec![level(0, "Start", "始まり"), level(7, "End?", "End?")])
            .to_bytes()
            .unwrap(),
        resource_fork: fork.to_bytes().unwrap(),
    }
    .to_bytes()
    .unwrap()
}

/// A scenario with its resources in the WAD.
fn windows_scenario() -> Vec<u8> {
    let entry = |index, name: &str, chunks: &[(&[u8; 4], &[u8])]| {
        let mut directory_data = vec![0; 8];
        directory_data.extend(name.as_bytes());
        directory_data.resize(74, 0);
        Level {
            index,
            directory_data,
            chunks: chunks
                .iter()
                .map(|(tag, data)| Chunk::new(Tag(**tag), data.to_vec()))
                .collect(),
        }
    };
    wad(vec![
        level(0, "Start", "始まり"),
        entry(128, "", &[(b"text", b"<x/>\r")]),
        entry(
            1600,
            "Title",
            &[(b"PICT", &[1]), (b"clut", &[2]), (b"snd ", &[3])],
        ),
    ])
    .to_bytes()
    .unwrap()
}

fn text<'a>(files: &'a Files, path: &str) -> &'a str {
    let file = files
        .get(path)
        .unwrap_or_else(|| panic!("{path} not in {:?}", files.keys()));
    std::str::from_utf8(file).unwrap()
}

/// Replaces text in a file.
fn edit(files: &mut Files, path: &str, from: &str, to: &str) {
    let edited = text(files, path).replace(from, to);
    files.insert(path.to_owned(), edited.into_bytes());
}

/// Merges files that must have a mistake, and returns where it is.
fn mistake(files: &Files) -> (String, Error) {
    match merge(files, MergeOptions::default()) {
        Err(Error::File { path, source }) => (path, *source),
        other => panic!("{other:?}"),
    }
}

#[test]
fn unchanged_scenarios_are_identical() {
    for scenario in [mac_scenario(), windows_scenario()] {
        let split = split(&scenario, None).unwrap();
        let merged = merge(&split.files, MergeOptions::default()).unwrap();
        assert!(merged.warnings.is_empty(), "{:?}", merged.warnings);
        assert!(merged.data == scenario);
    }
}

#[test]
fn files_have_the_layout_of_atque() {
    let split = split(&mac_scenario(), None).unwrap();
    let paths: Vec<_> = split.files.keys().map(String::as_str).collect();
    let expected = [
        "00 Start/A.lua",
        "00 Start/Start.ShPa",
        "00 Start/Start.phyA",
        "00 Start/Start.sceA",
        "00 Start/Start.term.txt",
        "00 Start/b.lua",
        "00 Start/map- 1.mml",
        "07 End-/A.lua",
        "07 End-/End-.ShPa",
        "07 End-/End-.phyA",
        "07 End-/End-.sceA",
        "07 End-/End-.term.txt",
        "07 End-/b.lua",
        "07 End-/map- 1.mml",
        "Level Select Names.txt",
        "Resources/53545223/00128.txt",
        "Resources/53545223/00129.bin",
        "Resources/74657874/00005.txt",
        "Resources/CLUT/01600.act",
        "Resources/PICT/01600.pct",
        "Resources/PICT/Resource Names.txt",
        "Resources/TEXT/-0012.txt",
        "Resources/term/01001.txt",
        "atque.toml",
    ];
    assert_eq!(paths, expected);
    assert_eq!(text(&split.files, "Level Select Names.txt"), "0 始まり\n");
    assert_eq!(
        text(&split.files, "Resources/PICT/Resource Names.txt"),
        "01600 \u{7F}題\n"
    );
    assert_eq!(
        text(&split.files, "Resources/term/01001.txt"),
        "#LOGON\n日本\n"
    );
    let warnings: Vec<_> = split.warnings.iter().map(ToString::to_string).collect();
    assert_eq!(
        warnings,
        [
            "Resources/PICT/01600.pct: kept as it is, because \
             picture data is outside the file",
            "Resources/53545223/00129.bin: kept as it is, because \
             the byte at offset 3 is not valid Shift_JIS"
        ]
    );
}

/// Makes an indexed PNG file with one color.
fn png_file(width: u32, color: [u8; 3]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, 2);
    encoder.set_color(png::ColorType::Indexed);
    encoder.set_palette(color.to_vec());
    let mut writer = encoder.write_header().unwrap();
    writer
        .write_image_data(&vec![0; 2 * width as usize])
        .unwrap();
    writer.finish().unwrap();
    file
}

#[test]
fn edited_pictures_change_their_color_table() {
    let mut files = split(&windows_scenario(), None).unwrap().files;
    files.remove("Resources/PICT/01600.pct").unwrap();
    let path = "Resources/PICT/01600.png";
    files.insert(path.to_owned(), png_file(614, [1, 2, 3]));
    edit(
        &mut files,
        "atque.toml",
        "resources",
        "cinemascope = [1600]\nresources",
    );
    let scenario = merge(&files, MergeOptions::default()).unwrap().data;
    let wad = WadFile::parse(&scenario).unwrap();
    let entry = &wad.levels[2];
    let table = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 2, 3, 3];
    assert_eq!(entry.chunk(Tag(*b"clut")).unwrap(), table);
    assert_eq!(entry.chunk(Tag(*b"PICT")).unwrap()[8..10], [1, 51]);

    // Now it is unchanged, so its color table is not touched.
    let mut files = split(&scenario, None).unwrap().files;
    assert!(text(&files, "atque.toml").contains("cinemascope = [1600]\n"));
    assert!(merge(&files, MergeOptions::default()).unwrap().data == scenario);
    files.insert("Resources/636c7574/01600.bin".to_owned(), vec![5]);
    let merged = WadFile::parse(&merge(&files, MergeOptions::default()).unwrap().data).unwrap();
    assert_eq!(merged.levels[2].chunk(Tag(*b"clut")), Some(&[5][..]));

    files.insert(path.to_owned(), png_file(300, [1, 2, 3]));
    assert_eq!(mistake(&files).0, path);
    files.remove(path);
    assert_eq!(mistake(&files).0, "atque.toml");
}

#[test]
fn edits_change_only_their_part() {
    let mut files = split(&windows_scenario(), None).unwrap().files;
    edit(&mut files, "00 Start/Start.term.txt", "接続中", "接続完了");
    edit(&mut files, "00 Start/A.lua", "2", "3");
    edit(&mut files, "Level Select Names.txt", "始まり", "終わり");
    let merged = WadFile::parse(&merge(&files, MergeOptions::default()).unwrap().data).unwrap();
    let mut expected = WadFile::parse(&windows_scenario()).unwrap();

    let (level, original) = (&merged.levels[0], &mut expected.levels[0]);
    assert_eq!(level.name().unwrap(), sjis("終わり"));
    let terminals = terminal::to_text(level.chunk(Tag::TERMINAL).unwrap(), ShiftJis).unwrap();
    assert!(terminals.text.contains("接続完了"));
    let lua = level.chunk(Tag(*b"LUAS")).unwrap();
    assert_eq!(lua, scripts(&[("A", "print(3)"), ("b", "print(1)")]));

    original.directory_data = level.directory_data.clone();
    for (chunk, original) in level.chunks.iter().zip(&mut original.chunks) {
        if [Tag::TERMINAL, Tag(*b"LUAS")].contains(&chunk.tag) {
            original.data = chunk.data.clone();
        }
    }
    assert_eq!(merged, expected);
}

#[test]
fn folders_of_the_original_atque_are_merged() {
    // Without settings, and without terminals and scripts in the .sceA file.
    let mut files = split(&mac_scenario(), None).unwrap().files;
    files.remove("atque.toml");
    for path in ["00 Start/Start.sceA", "07 End-/End-.sceA"] {
        let mut file = WadFile::parse(&files[path]).unwrap();
        file.levels[0]
            .chunks
            .retain(|chunk| ![*b"term", *b"LUAS", *b"MMLS"].contains(&chunk.tag.0));
        files.insert(path.to_owned(), file.to_bytes().unwrap());
    }
    files.insert("00 Start/.DS_Store".to_owned(), vec![]);
    let merged = merge(&files, MergeOptions::default()).unwrap();
    assert!(merged.warnings.is_empty());

    let copy = split(&merged.data, None).unwrap().files;
    for (path, data) in &files {
        if !path.ends_with(".sceA") && !path.ends_with(".DS_Store") {
            assert_eq!(copy.get(path), Some(data), "{path}");
        }
    }
}

#[test]
fn color_tables_have_the_layout_of_their_place() {
    let mut files = split(&windows_scenario(), None).unwrap().files;
    let mut file = vec![0; 772];
    file[..3].copy_from_slice(&[1, 2, 3]);
    file[769] = 1;
    files.insert("Resources/CLUT/00200.act".to_owned(), file);
    let table = |files: &Files| {
        let data = merge(files, MergeOptions::default()).unwrap().data;
        let resources = match MacBinary::parse(&data).unwrap() {
            Some(file) => ResourceFork::parse(&file.resource_fork).unwrap().resources,
            None => crate::resource::from_wad(&WadFile::parse(&data).unwrap()),
        };
        resources.into_iter().find(|r| r.id == 200).unwrap().data
    };
    let data = table(&files);
    assert_eq!(data.len(), 1542);
    assert_eq!(data[..12], [0, 1, 0, 0, 0, 0, 1, 1, 2, 2, 3, 3]);
    edit(&mut files, "atque.toml", "wad", "fork");
    let data = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 2, 3, 3];
    assert_eq!(table(&files), data);
}

#[test]
fn other_data_forks_are_kept() {
    let scenario = MacBinary::parse(&mac_scenario()).unwrap().unwrap();
    for data_fork in [b"anything".to_vec(), vec![]] {
        let file = MacBinary {
            data_fork,
            ..scenario.clone()
        }
        .to_bytes()
        .unwrap();
        let split = split(&file, None).unwrap();
        assert!(merge(&split.files, MergeOptions::default()).unwrap().data == file);
    }
    let bare = split(b"anything", None).unwrap();
    assert_eq!(
        merge(&bare.files, MergeOptions::default()).unwrap().data,
        b"anything"
    );
}

#[test]
fn missing_text_files_are_reported() {
    let scenario = windows_scenario();
    let mut files = split(&scenario, None).unwrap().files;
    files.retain(|path, _| !path.ends_with(".term.txt") && !path.ends_with(".mml"));
    files.insert("notes.md".to_owned(), vec![]);
    let merged = merge(&files, MergeOptions::default()).unwrap();
    assert!(merged.data == scenario);
    let warnings: Vec<_> = merged
        .warnings
        .into_iter()
        .map(|w| (w.path, w.kind))
        .collect();
    assert_eq!(
        warnings,
        [
            ("notes.md".to_owned(), WarningKind::Ignored),
            ("00 Start".to_owned(), WarningKind::MissingFile(".term.txt")),
            ("00 Start".to_owned(), WarningKind::MissingFile("mml")),
        ]
    );
}

#[test]
fn mistakes_name_the_file() {
    let files = split(&windows_scenario(), None).unwrap().files;
    let with = |path: &str, data: &[u8]| {
        let mut files = files.clone();
        files.insert(path.to_owned(), data.to_vec());
        mistake(&files)
    };
    let path = "00 Start/Start.term.txt";
    let (at, error) = with(
        path,
        "#TERMINAL 0\n#INFORMATION\n한\n#ENDTERMINAL".as_bytes(),
    );
    assert_eq!(at, path);
    assert!(matches!(error, Error::Unencodable { line: 3, .. }));

    assert_eq!(with(path, b"\xFF").0, path);
    assert_eq!(with("00 Start/Other.sceA", b"").0, "00 Start");
    assert_eq!(with("00 Other/a.sceA", b"").0, "00 Start");
    assert_eq!(with("05 Empty/a.lua", b"").0, "05 Empty");
    assert_eq!(with("00 Start/Start.phyA", b"x").0, "00 Start/Start.phyA");
    let patch = vec![0; (4 << 20) + 1];
    assert_eq!(with("00 Start/Start.ShPa", &patch).0, "00 Start/Start.ShPa");
    let picture = "Resources/PICT/01601.bmp";
    let (at, error) = with(picture, b"BM");
    assert_eq!(at, picture);
    assert!(matches!(error, Error::Invalid(_)));
    assert_eq!(with("Resources/TEXT/128.txt", b"").0, "Resources: text 128");
    assert_eq!(with("Resources/TEXT/0.txt", b"").0, "Resources: 0");
    let long = format!("0 {}", "あ".repeat(33));
    assert_eq!(
        with("Level Select Names.txt", long.as_bytes()).0,
        "Level Select Names.txt"
    );
    assert_eq!(with("atque.toml", b"x").0, "atque.toml");
}

#[test]
fn mac_roman_must_be_given() {
    let mut scenario = WadFile::parse(&windows_scenario()).unwrap();
    let level = &mut scenario.levels[0];
    let text = "#TERMINAL 0\n#INFORMATION\n“Hi”\n#ENDTERMINAL 0\n";
    level.chunks[3].data = terminal::from_text(text, MacRoman).unwrap();
    level.directory_data[8..].fill(0);
    level.directory_data[8..11].copy_from_slice(b"\xD2A\xD3");
    let scenario = scenario.to_bytes().unwrap();

    let split = split(&scenario, Some(MacRoman)).unwrap();
    assert_eq!(
        super::tests::text(&split.files, "Level Select Names.txt"),
        "0 “A”\n"
    );
    assert!(text_of_level(&split).contains("“Hi”"));
    assert!(merge(&split.files, MergeOptions::default()).unwrap().data == scenario);
}

fn text_of_level(split: &Split) -> &str {
    let path = split.files.keys().find(|path| path.ends_with(".term.txt"));
    text(&split.files, path.unwrap())
}

#[test]
fn damaged_scenarios_do_not_panic() {
    let scenario = windows_scenario();
    for index in 0..scenario.len() {
        for value in [0, 1, 0x7F, 0xFF] {
            let mut damaged = scenario.clone();
            damaged[index] = value;
            if let Ok(split) = split(&damaged, None) {
                let _ = merge(&split.files, MergeOptions::default());
            }
        }
        let _ = split(&scenario[..index], None);
    }
}

#[test]
fn a_comment_in_the_mml_sets_the_encoding() {
    const PATH: &str = "Resources/TEXT/00128.txt";
    let mml = |name: &str| format!("<marathon_levels><!-- Encode: {name} --></marathon_levels>");
    let first = |warnings: &[Warning]| warnings.first().map(|warning| warning.kind.clone());

    let mut files = split(&mac_scenario(), None).unwrap().files;
    files.insert(PATH.to_owned(), mml("UTF-8").into());
    // Wins over atque.toml, which says Shift_JIS.
    let merged = merge(&files, MergeOptions::default()).unwrap();
    assert_eq!(first(&merged.warnings), None);
    let copy = split(&merged.data, None).unwrap();
    assert!(text(&copy.files, "atque.toml").contains("encoding = \"utf-8\""));
    assert!(text_of_level(&copy).contains("接続中"));

    // An option wins, but the comment is wrong then.
    let options = MergeOptions {
        encoding: Some(ShiftJis),
        ..MergeOptions::default()
    };
    let other = WarningKind::OtherEncoding(TextEncoding::Utf8, ShiftJis);
    let merged = merge(&files, options).unwrap();
    assert_eq!(first(&merged.warnings), Some(other));

    // Not supported yet, so it changes nothing.
    files.insert(PATH.to_owned(), mml("Big5").into());
    let unknown = Some(WarningKind::UnknownEncoding("Big5".to_owned()));
    let merged = merge(&files, MergeOptions::default()).unwrap();
    assert_eq!(first(&merged.warnings), unknown);
    let copy = split(&merged.data, None).unwrap();
    assert_eq!(first(&copy.warnings), unknown);
    assert_eq!(copy.warnings[0].path, PATH);
    assert!(text(&copy.files, "atque.toml").contains("encoding = \"shift-jis\""));
}

/// Returns the entries of the WAD in a scenario file.
fn entries(file: &[u8]) -> Vec<Level> {
    let container = MacBinary::parse(file).unwrap();
    let data = container.map_or(file.to_vec(), |container| container.data_fork);
    WadFile::parse(&data).unwrap().levels
}

#[test]
fn editing_in_place_changes_only_one_terminal() {
    for file in [mac_scenario(), windows_scenario()] {
        let mut scenario = ScenarioFile::open(file.clone(), None).unwrap();
        assert_eq!(scenario.encoding(), ShiftJis);
        let levels = scenario.levels();
        assert_eq!((levels[0].index, levels[0].name.as_str()), (0, "始まり"));

        let level = levels.iter().find(|level| level.has_terminals).unwrap();
        let original = scenario.terminals(level.index).unwrap().text;
        let edited = original.replace("接続中", "切断\n完了");
        assert_ne!(edited, original);
        scenario.set_terminals(level.index, &edited).unwrap();
        assert!(scenario.is_changed());
        assert_eq!(scenario.terminals(level.index).unwrap().text, edited);

        let new = scenario.to_bytes().unwrap();
        let mut expected = entries(&file);
        let mut changed = 0;
        for (old, new) in expected.iter_mut().zip(entries(&new)) {
            if old.index == level.index && old.chunk(Tag::MAP_INFO).is_some() {
                let terminals = |level: &Level| level.chunk(Tag::TERMINAL).unwrap().to_vec();
                assert_ne!(terminals(old), terminals(&new));
                level::set_chunk(old, Tag::TERMINAL, terminals(&new));
                changed += 1;
            }
            assert_eq!(*old, new);
        }
        assert_eq!(changed, 1);
        let resources = |file: &[u8]| {
            MacBinary::parse(file)
                .unwrap()
                .map(|container| container.resource_fork)
        };
        assert_eq!(resources(&new), resources(&file));

        // Going back gives the original file, with the flags in the terminal.
        scenario.set_terminals(level.index, &original).unwrap();
        assert!(!scenario.is_changed());
        assert_eq!(scenario.to_bytes().unwrap(), file);
    }
}

#[test]
fn terminals_can_be_added_in_place() {
    let mut first = level(0, "Start", "Start");
    first.chunks.retain(|chunk| chunk.tag != Tag::TERMINAL);
    let file = wad(vec![first]).to_bytes().unwrap();
    let mut scenario = ScenarioFile::open(file.clone(), None).unwrap();
    assert!(!scenario.levels()[0].has_terminals);
    assert_eq!(scenario.terminals(0).unwrap().text, "");
    scenario.set_terminals(0, "").unwrap();
    assert_eq!(scenario.to_bytes().unwrap(), file);

    let text = ";\n#TERMINAL 0\n#INFORMATION\n新規\n#ENDTERMINAL 0\n";
    scenario.set_terminals(0, text).unwrap();
    let scenario = ScenarioFile::open(scenario.to_bytes().unwrap(), None).unwrap();
    assert!(scenario.levels()[0].has_terminals);
    assert_eq!(scenario.terminals(0).unwrap().text, text);
}

#[test]
fn mistakes_leave_the_opened_terminals() {
    let mut scenario = ScenarioFile::open(mac_scenario(), None).unwrap();
    let text = scenario.terminals(0).unwrap().text;
    let error = scenario.set_terminals(0, &text.replace("接続中", "😀"));
    assert!(matches!(error, Err(Error::Unencodable { line: 4, .. })));
    assert!(!scenario.is_changed());
    assert!(scenario.set_terminals(5, &text).is_err());
    assert!(scenario.terminals(5).is_err());
}

#[test]
fn only_maps_with_distinct_levels_can_be_edited() {
    let twice = wad(vec![level(1, "a", "a"), level(1, "b", "b")]);
    for file in [
        b"text".to_vec(),
        wad(Vec::new()).to_bytes().unwrap(),
        twice.to_bytes().unwrap(),
    ] {
        let result = ScenarioFile::open(file, None);
        assert!(matches!(result, Err(Error::Invalid(_))));
    }
}

#[test]
fn terminal_pictures_are_found_like_in_the_game() {
    // One color for each picture, to tell them apart.
    let pict = |color: u8| {
        let bitmap: Vec<u8> = [
            &b"BM"[..],
            &[0; 8],
            &[
                54, 0, 0, 0, 40, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 24, 0,
            ],
            &[0; 24],
            &[color, color, color, 0],
        ]
        .concat();
        crate::picture::from_file(&bitmap, false, None, PictureMode::Legacy)
            .unwrap()
            .data
    };
    let entry = |index, data| Level {
        index,
        directory_data: vec![0; 74],
        chunks: vec![Chunk::new(resources::PICTURE, data)],
    };
    let mut first = level(0, "Start", "Start");
    first.chunks.push(Chunk::new(resources::PICTURE, pict(1)));
    let levels = vec![
        first,
        entry(5, pict(2)),
        entry(6, pict(3)),
        entry(10006, pict(4)),
        entry(7, pict(5)),
        entry(8, vec![0; 20]),
    ];
    let fork = ResourceFork {
        attributes: 0,
        resources: vec![resource(b"PICT", 7, None, &pict(6))],
    };
    let file = MacBinary {
        data_fork: wad(levels).to_bytes().unwrap(),
        resource_fork: fork.to_bytes().unwrap(),
        ..MacBinary::default()
    };
    let scenario = ScenarioFile::open(file.to_bytes().unwrap(), None).unwrap();
    for (id, color) in [(0, 1), (5, 2), (6, 4), (10006, 4), (7, 6)] {
        let image = scenario.picture(id).unwrap().unwrap();
        assert_eq!((image.width, image.height), (1, 1));
        assert_eq!(image.format, ImageFormat::Png);
        let expected = crate::picture::to_image(&pict(color)).unwrap();
        assert_eq!(image, expected, "{id}");
    }
    assert_eq!(scenario.picture(9), Ok(None));
    assert_eq!(scenario.picture(i16::MAX), Ok(None));
    assert!(scenario.picture(8).is_err());
}

#[test]
fn layouts_follow_the_edits() {
    let mut scenario = ScenarioFile::open(mac_scenario(), None).unwrap();
    let text = scenario.terminals(0).unwrap().text;
    scenario
        .set_terminals(0, &text.replace("接続中", "切断"))
        .unwrap();
    let layout = scenario.terminal_layout(0).unwrap();
    assert_eq!(layout.len(), 2);
    assert_eq!(layout[0].groups[0].lines[0][0].text, "切断");
    assert!(scenario.terminal_layout(5).is_err());
}

/// Returns the width of the frame of each picture in both forks, by number.
fn frame_widths(file: &[u8]) -> BTreeMap<i16, u16> {
    let container = MacBinary::parse(file).unwrap().unwrap();
    let mut resources = ResourceFork::parse(&container.resource_fork)
        .unwrap()
        .resources;
    for level in entries(file) {
        if let Some(data) = level.chunk(resources::PICTURE) {
            resources.push(resource(b"PICT", level.index, None, data));
        }
    }
    let width = |data: &[u8]| u16::from_be_bytes([data[8], data[9]]);
    resources
        .iter()
        .map(|resource| (resource.id, width(&resource.data)))
        .collect()
}

#[test]
fn wide_terminal_pictures_get_their_frame() {
    let pict = |width| {
        crate::picture::from_file(
            &png_file(width, [1, 2, 3]),
            false,
            None,
            PictureMode::Legacy,
        )
        .unwrap()
        .data
    };
    let text = ";\n#TERMINAL 0\n#LOGON 5\n#PICT 0\n#PICT 1\n#PICT 2 RIGHT\n#PICT 3 CENTER\n\
                #PICT 4\n#ENDTERMINAL 0\n";
    let mut first = level(0, "Start", "Start");
    let chunk = terminal::from_text(text, ShiftJis).unwrap();
    level::set_chunk(&mut first, Tag::TERMINAL, chunk);
    first.chunks.push(Chunk::new(resources::PICTURE, pict(614)));
    let pictures = [
        (1, 614),
        (2, 614),
        (3, 614),
        (4, 613),
        (5, 614),
        (6, 614),
        (10001, 614),
    ];
    let fork = ResourceFork {
        attributes: 0,
        resources: pictures
            .map(|(id, width)| resource(b"PICT", id, None, &pict(width)))
            .to_vec(),
    };
    let file = MacBinary {
        data_fork: wad(vec![first]).to_bytes().unwrap(),
        resource_fork: fork.to_bytes().unwrap(),
        ..MacBinary::default()
    }
    .to_bytes()
    .unwrap();
    // Not the centered ones, the narrower one and the one that no terminal shows.
    let expected = BTreeMap::from([
        (0, 307),
        (1, 307),
        (2, 307),
        (3, 614),
        (4, 613),
        (5, 614),
        (6, 614),
        (10001, 307),
    ]);

    let scenario = ScenarioFile::open(file.clone(), None).unwrap();
    let saved = scenario.to_bytes().unwrap();
    assert_eq!(saved.len(), file.len());
    assert_eq!(frame_widths(&saved), expected);
    let again = ScenarioFile::open(saved.clone(), None).unwrap();
    assert_eq!(again.to_bytes().unwrap(), saved);

    let files = split(&file, None).unwrap().files;
    for pictures in [None, Some(PictureMode::Embed)] {
        let options = MergeOptions {
            pictures,
            ..MergeOptions::default()
        };
        let merged = merge(&files, options).unwrap();
        assert!(merged.warnings.is_empty());
        assert_eq!(frame_widths(&merged.data), expected);
    }
}

#[test]
fn warnings_tell_the_level_and_the_file() {
    let place = |path: &str, kind| {
        let path = path.to_owned();
        let warning = Warning { path, kind };
        let place = warning.place();
        let text = |part: Option<&str>| part.unwrap_or("-").to_owned();
        (place.level, text(place.level_name), text(place.file))
    };
    let part = |level, name: &str, file: &str| (level, name.to_owned(), file.to_owned());
    for (path, expected) in [
        ("01 a b/a b.term.txt", part(Some(1), "a b", "a b.term.txt")),
        ("01 a/x/y.txt", part(Some(1), "a", "x/y.txt")),
        ("01/a.sceA", part(Some(1), "-", "a.sceA")),
        (
            "Resources/PICT/1.pct",
            part(None, "-", "Resources/PICT/1.pct"),
        ),
        ("01 notes.txt", part(None, "-", "01 notes.txt")),
    ] {
        assert_eq!(place(path, WarningKind::Ignored), expected);
    }
    let lost = WarningKind::Lost("the name in the level selection");
    assert_eq!(place("01 a", lost), part(Some(1), "a", "-"));
}
