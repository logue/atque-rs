# Desktop App

Like the [`atque` command](./command-line.md), the app splits a scenario into a folder of files that you can edit, and merges the folder again. It can also edit terminals without a split. The notes on that page about text, pictures and `atque.toml` apply here, too.

## Installation

Download the file for your system from the [releases page](https://github.com/logue/atque-rs/releases): `.msi` for Windows, `.dmg` for macOS (`aarch64` for Apple silicon, `x64` for Intel), and `.AppImage`, `.deb` or `.rpm` for Linux.

The apps are not signed with a paid certificate, so the system warns you the first time:

- **Windows**: Select **More info**, then **Run anyway**.
- **macOS**: Close the warning, open **Privacy & Security** in System Settings, and select **Open Anyway**.

Keep a copy of the original scenario. This is an early version, and merged scenarios have had little testing in the game.

## Split

![Split](/assets/split.png)

1. On the **Split** tab, choose the scenario file (`.sceA`) or images file (`.imgA`). The app suggests a folder next to it.
2. To use another folder, choose one. It must be new or empty, so that edited files are never overwritten.
3. For English scenarios, set **Text encoding** to Mac OS Roman.
4. Press **Split**.

## Merge

![Merge](/assets/merge.png)

1. On the **Merge** tab, choose the folder, then the destination file (`.sceA` or `.imgA`). For a folder split from an images file, change the extension of the destination to `.imgA`. Keep the original scenario, and save under another name.
2. Change **Text encoding** and **PNG pictures** if needed. By default, the settings in `atque.toml` apply.
3. Press **Merge**.

If you merge again after more edits, the app replaces the same destination file without asking.

If something is wrong, the app shows the file to fix and writes no scenario. Warnings do not stop a split or merge.

## Edit Terminals

![Edit Terminals](/assets/edit_terminals.png)

On the **Edit terminals** tab, you can edit the terminals of a scenario file without splitting it. Everything else in the file stays the same, except for the frame of wide pictures (see below).

1. Choose the scenario file (`.sceA`), then a **Level**. For English scenarios, set **Text encoding** to Mac OS Roman.
2. Edit the text. It has the same format as the `.term.txt` files. The preview next to it shows the group that the cursor is in, with the line breaks of the game.
3. Mistakes are listed below the preview. Press one to move the cursor there. They are also marked in the text.
4. Press **Save**. The first time, the app asks for a file; keep the original scenario. After that, it replaces the same file without asking.

The editor colors directives and codes. The background of `$C0` to `$C7` is the color that they set, and text is bold, italic or underlined as in the game. Codes can be combined in any order, for example `$C1$Bbold$C2Red$b`. Press <kbd>Ctrl</kbd>+<kbd>F</kbd> (<kbd>⌘</kbd>+<kbd>F</kbd> on macOS) to search and replace within the level. Undo goes back only until you select another level.

Levels with changes are marked with `*`, and all of them are saved together. Nothing can be saved while a level has errors.

The preview uses the same font as Aleph One JP, also for bold and italic text. It comes with the app. For scenarios in Mac OS Roman, the preview uses Courier Prime if it is installed on your computer, and otherwise IBM Plex Mono. It shows only pictures that are in the scenario file. Pictures that are 614 pixels wide cover the whole terminal, with the text on top. If such a picture has lost its Cinemascope frame, Aleph One shows it smaller. A note says so, and saving adds the frame. **Save as** also does this without other changes.

The text colors come from the [settings](#terminal-text-colors).

### Terminal Text Colors

![settings](/assets/settings.png)

Open **Settings** with the gear button at the top, and select the **Terminal text colors** for the editor and the preview. Scenario files do not change.

- **Marathon**: the default colors of the game. The app starts with them.
- **Marathon RubiconX**: the colors of RubiconX, where `$C4`, `$C5` and `$C7` are different.
- **Custom**: you can change each color of `$C0` to `$C7`.

To use the colors of another scenario, press **Import from MML** and choose an MML file, for example from the `Scripts` folder of the scenario. Only the colors that the file sets replace the current ones, and the result is saved as Custom. The previous custom colors are lost. The app reads the `<color>` elements 18 to 25 in `<interface>`.

The settings are saved in `settings.toml` in this folder:

| System  | Folder                                             |
| ------- | -------------------------------------------------- |
| Windows | `%APPDATA%\dev.logue.atque-rs`                     |
| macOS   | `~/Library/Application Support/dev.logue.atque-rs` |
| Linux   | `~/.config/dev.logue.atque-rs`                     |

```toml
[terminal-colors]
scheme = "custom" # marathon, rubicon or custom
custom = ["#00ff00", "#ffffff", "#ff0000", "#009c00", "#a4adeb", "#a5a5a5", "#af0000", "#7177a3"]
```

If you edit this file yourself, restart the app to use the changes.

![Edit Terminals (Rubicon)](/assets/edit_terminals_rubicon.png)

## Check Terminals

![Check Terminals](/assets/check_terminals.png)

On the **Check terminals** tab, choose a split folder and press **Check**. The app lists mistakes with their file, line and column, and changes no files. See [Command Line](./command-line.md#check-terminals) for what it finds.
