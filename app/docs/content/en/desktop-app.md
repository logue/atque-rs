# Desktop App

Like the [`atque` command](./command-line.md), the app splits a scenario into a folder of files that you can edit, and merges the folder again. It can also edit terminals without a split. The notes on that page about text, pictures and `atque.toml` apply here, too.

There are no ready-made downloads yet. See the build page for your operating system, such as [macOS](./build-macos.md).

## Split

1. On the **Split** tab, choose the scenario file. The app suggests a folder next to it.
2. To use another folder, choose one. It must be new or empty, so that edited files are never overwritten.
3. For English scenarios, set **Text encoding** to Mac OS Roman.
4. Press **Split**.

## Merge

1. On the **Merge** tab, choose the folder, then the destination file. Keep the original scenario, and save under another name.
2. Change **Text encoding** and **PNG pictures** if needed. By default, the settings in `atque.toml` apply.
3. Press **Merge**.

If you merge again after more edits, the app replaces the same destination file without asking.

If something is wrong, the app shows the file to fix and writes no scenario. Warnings do not stop a split or merge.

## Edit Terminals

On the **Edit terminals** tab, you can edit the terminals of a scenario file without splitting it. Everything else in the file stays the same, except for the frame of wide pictures (see below).

1. Choose the scenario file, then a **Level**. For English scenarios, set **Text encoding** to Mac OS Roman.
2. Edit the text. It has the same format as the `.term.txt` files. The preview next to it shows the group that the cursor is in, with the line breaks of the game.
3. Mistakes are listed below the preview. Press one to move the cursor there. They are also marked in the text.
4. Press **Save**. The first time, the app asks for a file; keep the original scenario. After that, it replaces the same file without asking.

The editor colors directives and codes. The background of `$C0` to `$C7` is the color that they set, and text is bold, italic or underlined as in the game. Codes can be combined in any order, for example `$C1$Bbold$C2Red$b`. Press <kbd>Ctrl</kbd>+<kbd>F</kbd> (<kbd>⌘</kbd>+<kbd>F</kbd> on macOS) to search and replace within the level. Undo goes back only until you select another level.

Levels with changes are marked with `*`, and all of them are saved together. Nothing can be saved while a level has errors.

The preview uses the fonts of your computer. It comes closest to Aleph One JP if Source Han Mono is installed. It shows only pictures that are in the scenario file. Pictures that are 614 pixels wide cover the whole terminal, with the text on top. If such a picture has lost its Cinemascope frame, Aleph One shows it smaller. A note says so, and saving adds the frame. **Save as** also does this without other changes.

The text colors follow the MML in the `Scripts` folder next to the scenario or one folder above. In `<interface>`, the `<color>` elements 18 to 25 are the colors of `$C0` to `$C7`. Changes by plugins or by MML inside the scenario file are not shown.

## Check Terminals

On the **Check terminals** tab, choose a split folder and press **Check**. The app lists mistakes with their file, line and column, and changes no files. See [Command Line](./command-line.md#check-terminals) for what it finds.
