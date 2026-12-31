# Command Line

The `atque` command splits a scenario into a folder of editable files, and merges the folder again.

## Installation

Run this in the repository:

```bash
cargo install --path crates/atque
```

## Splitting

```bash
atque split "Map.sceA" "Map"
```

- Images files, such as `Images.imgA`, can be split too.
- The folder must be new or empty, so that a split never replaces edited files. Hidden files, such as `.git`, may be in it.
- Text is written in UTF-8. The encoding of the scenario is detected as Shift_JIS or UTF-8. For English scenarios, add `--encoding mac-roman`.
- Pictures are written as PNG. Save indexed pictures as indexed PNG again, or they become 32-bit pictures.

## Merging

```bash
atque merge "Map" "New Map.sceA"
```

- An existing file is only replaced with `--force`. Keep a copy of the original scenario.
- The text is converted to the encoding in `atque.toml`, or to Shift_JIS without that file. `--target-encoding` selects another one: `shift-jis` or `mac-roman`.
- `--pictures` selects how to store the PNG files:
  - `legacy` converts them to `PICT` bitmaps, which every version of the game can read.
  - `embed` stores the PNG files themselves. Only Aleph One can show them.
- Without `--pictures`, unchanged pictures stay as they were. Others use the mode in `atque.toml`, or `legacy` without it.
- An error names the file that must be corrected, and no scenario is written.

Warnings do not stop a split or merge. For the files in the folder, see [Split Folder Layout](./design/folder-layout.md).
