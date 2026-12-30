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
│   │   ├── 01600.bmp
│   │   └── Resource Names.txt
│   ├── TEXT
│   ├── snd
│   ├── term
│   └── 6e6f6e65
│       └── 00128.bin
└── Level Select Names.txt
```

- A level folder is the level index with at least two digits, a space, and the name from the directory. The files in it use the name from `Minf`.
- `.sceA` and `.phyA` are WAD files with one level, at index 0.
- `Resources` has a folder for each type. Unknown types use their four bytes as 8 hexadecimal digits.
- Resource files are named after the ID, with 5 digits.
- `Resource Names.txt` and `Level Select Names.txt` have one line for each name: the number, a space and the name. The latter lists only levels whose name in the directory differs from `Minf`.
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
- A file that cannot be merged is an error. The original Atque often logs it and goes on without the file.
