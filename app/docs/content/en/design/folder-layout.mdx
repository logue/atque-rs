# Split Folder Layout

A split writes a folder that people edit, and a merge reads it back. Atque-rs uses the same layout as the original Atque, so that folders can move between the two.

## Layout

```tree
[scenario folder]
├── 00 Level Name
│   ├── Level Name.sceA
│   ├── Level Name.phyA
│   ├── Level Name.ShPa
│   ├── Level Name.SnPa
│   ├── Level Name.term.txt
│   ├── script.lua
│   └── script.mml
├── Resources
│   ├── CLUT
│   ├── PICT
│   │   ├── 01600.png
│   │   └── Resource Names.txt
│   ├── TEXT
│   ├── snd
│   ├── term
│   └── 6e6f6e65
│       └── 00128.bin
├── Level Select Names.txt
└── atque.toml
```

- A level folder is the level index with at least two digits, a space, and the name of the level from `Minf`. The files in it use the same name. The original Atque names the folder after the directory instead, which is the name in the level selection. A merge only reads the index.
- `.sceA` and `.phyA` are WAD files with one level, at index 0.
- `Resources` has a folder for each type. Unknown types use their four bytes as 8 hexadecimal digits.
- Resource files are named after the ID, with 5 digits.
- `Resource Names.txt` and `Level Select Names.txt` have one line for each name: the number, a space and the name. The latter lists only levels whose name in the directory differs from `Minf`.
- `atque.toml` is an addition of Atque-rs. It has the encoding of the scenario, the place of the resources (`fork` or `wad`), the name inside of the file, the type and creator in Mac OS, the numbers of the Cinemascope pictures, and how to store new pictures. The original Atque ignores it, and a folder without it can be merged too.
- If the data fork is not a Marathon 2 map, it is written as `Data.bin` instead of the level folders.

## Merging

- Files are recognized by their extension, and hidden files are ignored. A level folder must contain a `.sceA` file.
- A physics model must have all five chunks.
- Shapes and sounds patches must not exceed 4 MiB.
- Scripts are sorted by name, ignoring case.
- The result is a MacBinary file. If the resources do not fit in a resource fork, they go into the WAD as in the Windows 95 version, unless their IDs overlap with the levels.

## Decisions

- Text files are written in UTF-8.
- Characters that a file name cannot contain are replaced on every OS in the same way, so that the same scenario always gives the same folder. The original Atque decides by the OS.
- Negative resource IDs are written with the sign first, such as `-0012`. The original Atque writes `00-12`, which it reads back as 0.
- A merge writes the resources to where they were. Text is `TEXT` in a resource fork and `text` in a WAD.
- The `.sceA` file also keeps the terminals and scripts. A merge uses them if the text files are missing, which gives a warning, and for the terminals and scripts that have not changed. The original Atque replaces them with the files.
- A resource with the same number as a level, as in Marathon RubiconX, stays in the `.sceA` file of that level.
- A split writes pictures as `.png`, which the original Atque cannot merge. A picture that is not a single bitmap stays a `.pct` file, which gives a warning.
- Color tables are written as `.act` and sounds as `.wav`. If such a file cannot hold everything in a color table, or if a sound is compressed, the resource stays a `.bin` file in the folder of its type in hexadecimal, which gives a warning.
- A merge also reads the `.bmp`, `.jpg`, `.act` and `.wav` files of the original Atque.
- A level name can end with half of a character, because its field has only 65 bytes. A split removes that byte and reports it.
- The dates of a MacBinary file, the attributes of resources, and data after the end of a name are not kept. The games do not use them.
- A file that cannot be merged is an error. The original Atque often logs it and goes on without the file.
