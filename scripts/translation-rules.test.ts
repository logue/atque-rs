import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';

import { containsTerm, getTranslationContext, lintTranslation } from './translation-rules.ts';

/** The real guide, so that a change to its format is noticed. */
const guidelines = await readFile(new URL('../TRANSLATION.md', import.meta.url), 'utf-8');

void test('finds terms in English and Japanese', () => {
  assert.ok(containsTerm('Open the file', 'open'));
  assert.ok(!containsTerm('Reopened', 'open'));
  assert.ok(containsTerm('ファイルを保存する', '保存'));
  assert.ok(containsTerm('Install C++ libraries', 'C++'));
});

void test('returns the general rules and only the matching terms', () => {
  const context = getTranslationContext(guidelines, 'Saved successfully');
  assert.match(context, /^# Translation Guidelines/);
  assert.match(context, /^### Save \/ /m);
  assert.doesNotMatch(context, /^### Open \/ /m);
  assert.match(getTranslationContext(guidelines, 'Hello'), /None\. Follow the general rules\.$/);
});

void test('rejects a guide without terms', () => {
  assert.throws(() => getTranslationContext('# Guide', 'Save'), /Terms/);
});

void test('accepts correct translations', () => {
  const pairs = [
    ['{a} of {b}', '{b}のうち{a}'],
    ['Hi {name}', '{ name }さん、こんにちは'],
    ['one file | {n} files', '{n}個のファイル'],
    ['Run `pnpm run dev`.', '`pnpm run dev`を実行します。'],
    [
      'See [setup](./setup.md#install).',
      '[セットアップ](./setup.md#インストール)を参照してください。'
    ],
    ['Supports macOS 10.15', 'macOS 10.15に対応'],
    ['100% done', '100%完了']
  ];
  for (const [source, translation] of pairs) {
    assert.deepEqual(lintTranslation(source, translation), [], source);
  }
});

void test('reports broken translations', () => {
  const cases: [string, string, RegExp][] = [
    ['Save', ' ', /empty/],
    ['Hi {name}', 'こんにちは', /Placeholders: missing \{name\}/],
    ['You have { $n } mails', 'メールがあります', /Placeholders/],
    ['%1$s files', 'ファイル', /Placeholders/],
    ["a{'@'}b", 'ab', /Placeholders/],
    ['About @:app.title', 'このアプリについて', /Linked messages/],
    ['no cars | one car | {n} cars', 'なし | {n}台', /Plural forms/],
    ['Run `pnpm run dev`', '`開発`を実行', /Inline code/],
    ['[a](./a.md)', '[a](./b.md)', /Link targets/],
    ['# A\n\n## B', '# A', /Headings/],
    ['```bash\npnpm i\n```\ntext', '本文', /Code blocks/],
    ['- a\n- b', '- a', /List items/],
    ['| a |\n| - |\n| b |', '| a |\n| - |', /Table rows/],
    [':::tip\na\n:::', ':::info\na\n:::', /Callouts/],
    ['Rspress settings', 'Rspress の設定', /Space between/],
    ['Run `a`', '`a` を実行', /Space between/],
    ['Hello.', 'こんにちは.', /Half-width/]
  ];
  for (const [source, translation, expected] of cases) {
    assert.match(lintTranslation(source, translation).join('\n'), expected, source);
  }
});
