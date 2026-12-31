# Desktop App

The app does the same as the [`atque` command](./command-line.md): it splits a scenario into a folder of files that you can edit, and merges the folder again. The notes on that page about text, pictures and `atque.toml` apply here, too.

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

## Check Terminals

On the **Check terminals** tab, choose a split folder and press **Check**. The app lists mistakes with their file, line and column, and changes no files. See [Command Line](./command-line.md#check-terminals) for what it finds.
