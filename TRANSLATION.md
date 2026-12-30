# Translation Guidelines

Rules for translating the UI strings and the documentation of this repository. English (`en`) is the source language and Japanese (`ja`) is the only translation.

AI agents get this guide through the `translation-guard` MCP server (`scripts/translation-mcp.ts`). `get_translation_context` returns everything above "Terms" together with the terms that occur in the source text, and `lint_translation` checks the rules marked **(lint)**.

## Scope

| Content        | Source                       | Translation                  |
| -------------- | ---------------------------- | ---------------------------- |
| Shared UI text | `app/ui/src/locales/en.yaml` | `app/ui/src/locales/ja.yaml` |
| Component text | `en` in the `<i18n>` block   | `ja` in the same block       |
| Documentation  | `app/docs/content/en/`       | `app/docs/content/ja/`       |

- Change both languages in the same commit. Keep the same keys, file names and `_meta.json` entries in both.
- Do not translate code comments, log messages, `AGENTS.md`, `README.md` or anything under `.github/`.

### Splitting This Guide by Language

One file is enough while Japanese is the only translation. When more languages make it too long, the rules of each language may move to `translation/<locale>.md`, such as `translation/ja.md`. There is no fixed time for this. When you split it:

- Keep here what applies to every language: the scope, the names that are not translated, placeholders, document structure, and "One Sentence, One Key".
- Move what depends on the language: spacing, punctuation, tone, plural forms, and the "Terms" with their translations.
- Do not repeat a rule in both places. If they conflict, the file of the language wins.
- Move all languages at once, and in the same change make `scripts/translation-mcp.ts` take the target locale and return this file together with the file of that language. Until then the server reads only this file.

## Rules for All Text

- Do not translate product and tool names: Atque, Marathon, Aleph One, Fullerene, Tauri, Rust, Cargo, Vue, Pinia, Carbon, Rstack, Rsbuild, Rspress, Node.js, pnpm, vcpkg, Docker, Homebrew, Chocolatey, GitHub, Windows, macOS, Linux.
- Do not put spaces between Japanese text and ASCII words, numbers or inline code: `Rspressの設定`, not `Rspress の設定`. Spaces inside an English name stay: `Docker Desktopの設定`. **(lint)**
- Use full-width punctuation (`、`, `。`) in Japanese sentences. **(lint)**
- Keep the long vowel mark in katakana: `サーバー`, `ユーザー`, `フォルダー`, `パラメーター`.

## UI Text

- Labels, menu items and buttons are short noun phrases or plain verbs without `です` or `ます`: `保存`, `閉じる`.
- Messages and descriptions are full sentences in the polite form: `保存しました`, `テキストを入力してください`.
- First decide whether the text is an action, a state or a result. English often uses one word for all of them, Japanese does not. See "Terms".
- One sentence is one key. Never build a sentence from several keys, or by joining a key with other text in code: the word order differs between languages, and a fragment cannot be translated on its own. See "One Sentence, One Key".
- Keep vue-i18n syntax: `{name}`, `{0}`, `{'@'}` and `@:key`. The order may change. **(lint)**
- Japanese has one plural form. Translate `one file | {n} files` as `{n}個のファイル`, without `|`. **(lint)**

### One Sentence, One Key

Do not split a sentence, even when a value, a link or styled text stands in the middle:

```yaml
# Wrong: rendered as t('key1') + count + t('key2')
key1: There is a
key2: apple(s).
```

Put the whole sentence in one key, with placeholders for the values and plural forms instead of `(s)`:

```yaml
en:
  apples: There is one apple. | There are {count} apples.
ja:
  apples: りんごが{count}個あります。
```

- In code, pass the values: `t('apples', { count }, count)`.
- For a link or styled text inside the sentence, use `<i18n-t keypath="..." scope="parent">` with a slot for each placeholder.
- This includes separators and prefixes: write `Version: {version}`, not a label, a `': '` and a value.
- Texts that stand alone, such as a field label or a table heading, keep their own keys.
- If the source is already split, merge its keys first and then translate. Do not translate the fragments.

## Documentation

- Use the polite form (です・ます) in sentences. Headings are noun phrases.
- Keep the structure of the source: the same headings, list items, tables, code blocks and callouts (`:::`) in the same order. **(lint)**
- Keep commands, paths, keys and API names in backticks unchanged. **(lint)**
- In code blocks, translate only comments, sample output and the labels of `tree` diagrams.
- Keep link targets. Only the anchor may differ, because it follows the translated heading. **(lint)**
- In frontmatter translate only `title` and `description`. In `_meta.json` translate only `label`.

## Terms

Each `###` heading lists the spellings that select the entry, separated by `/` with a space on both sides. Write each form of a word that should match, in either language.

### Open / Opened / 開く

- Action (menu, button): `開く`.
- State ("the dialog is open"): `開いている`. Never use `開く` for a state.

### Save / Saving / Saved / 保存

- Action: `保存`.
- In progress: `保存しています…`.
- Result: `保存しました`.

### Close / Closed / 閉じる

- Action: `閉じる`.
- State: `閉じている`.

### Cancel / Cancelled / Canceled / キャンセル

- Action: `キャンセル`.
- Result: `キャンセルされました`.

### Process / Processing / Processed / 処理

- Action: `処理`.
- In progress: `処理しています…`.
- Result: `処理されました`.

### Loading / 読み込み

- In progress: `読み込んでいます…`. Do not use `ロード中`.

### Settings / 設定

- Settings of the app or of a tool: `設定`.

### Preferences / 初期設定

- The menu item: `初期設定`, which keeps it apart from `設定` (Settings).

### Quit / Exit / 終了

- Quitting the app: `終了`. Closing one window or dialog is `閉じる`.

### View / 表示

- The menu and the action: `表示`. Do not use `ビュー`.

### About / このアプリについて

- The menu item: `このアプリについて`.
- As a preposition in a sentence it is translated normally (`について`).

### Build / Builds / ビルド

- The process or its result: `ビルド`. Do not use `構築` for building the app; `構築` is for setting up an environment.
- Next to a date in the About dialog: `ビルド日時`.

### Release / Releases / リリース

- A published version or publishing it: `リリース`.
- The build type ("release build"): `リリースビルド`.

### Publish / Publishing / 公開

- Making a package or a release available: `公開`.
