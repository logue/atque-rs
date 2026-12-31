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

## Check Terminals

```bash
atque lint "Map"
```

`atque lint` finds mistakes in the terminals of a split folder. It is independent of a merge and changes no files. You can also give it a single `.term.txt` file.

Errors keep the folder from being merged:

- Mistakes in the structure, such as a missing `#ENDTERMINAL`.
- Characters that do not exist in the encoding of the scenario.

Warnings are about text that is valid, but probably not meant that way:

- A line that looks like a misspelled group, such as `#INFOMATION`.
- `$C` without a color from 0 to 7.
- A terminal without any translated text, if other terminals in the folder are translated.
- Garbled characters of an English scenario, such as `Itﾕs` for `It’s`. They are only found in Shift_JIS scenarios.

Text that is garbled on purpose can cause warnings, too. If a line should really start with something like `#INFOMATION`, write a code without effect before it, such as `$C0`.

Each line of the output starts with the file, line and column. The command only fails if there are errors.

## Encoding in the Scenario

A comment in the MML for the whole scenario, the text resource 128 (`Resources/TEXT/00128.txt`), can tell the encoding:

```xml
<marathon_levels>
  <!-- Encode: Shift_JIS -->
</marathon_levels>
```

- The names are `Shift_JIS`, `Mac OS Roman` and `UTF-8`. Others, such as `Big5`, are not supported yet and cause a warning.
- A split uses the comment instead of detecting the encoding. A merge and a check use it instead of `atque.toml`.
- `--encoding` and `--target-encoding` still win, with a warning if they differ from the comment.
- Only Atque-rs reads the comment. It does not change how the game shows text.
