<script setup lang="ts">
import { computed, onMounted, shallowRef, useTemplateRef, watch } from 'vue';
import { useI18n } from 'vue-i18n';

import { carbonDark, carbonLight } from '@c60/codemirror-theme';
import { insertNewline } from '@codemirror/commands';
import { type Diagnostic, linter, lintGutter, setDiagnostics } from '@codemirror/lint';
import { type Extension, Prec, type Text } from '@codemirror/state';
import { EditorView, keymap } from '@codemirror/view';
import CodeMirror from 'vue-codemirror6';

import { terminal } from '@/plugins/terminalLanguage';
import { useConfigStore } from '@/store';

import type { Finding } from '@/composables/useAppCommands';

/** Texts of CodeMirror by their key in the messages below. */
const PHRASES = {
  find: 'Find',
  replace_with: 'Replace',
  next: 'next',
  previous: 'previous',
  all: 'all',
  match_case: 'match case',
  regexp: 'regexp',
  by_word: 'by word',
  replace: 'replace',
  replace_all: 'replace all',
  close: 'close',
  go_to_line: 'Go to line',
  go: 'go',
  current_match: 'current match',
  on_line: 'on line',
  replaced_match: 'replaced match on line $',
  replaced_matches: 'replaced $ matches',
  diagnostics: 'Diagnostics',
  no_diagnostics: 'No diagnostics'
} as const;

const { label, colors, findings } = defineProps<{
  /** Accessible name */
  label: string;
  /** Colors of `$C0` to `$C7` as `#rrggbb` */
  colors: string[];
  /** Problems to mark in the text */
  findings: Finding[];
}>();
/** Text of the terminals */
const text = defineModel<string>({ required: true });
/** Line of the cursor, counted from 1 */
const line = defineModel<number>('line', { required: true });

const { t } = useI18n();
const config = useConfigStore();

const editor = useTemplateRef<InstanceType<typeof CodeMirror>>('editor');
const view = shallowRef<EditorView>();

/** Styles that differ from the Carbon theme */
const theme = {
  '&': { blockSize: '100%' },
  '&.cm-focused': { outline: '2px solid var(--cds-focus)', outlineOffset: '-2px' }
};

/** Extensions that stay the same */
const fixed: Extension[] = [
  // The default key also changes the spaces at the start of lines: full-width
  // ones become half-width ones.
  Prec.highest(keymap.of([{ key: 'Enter', run: insertNewline }])),
  // Keeps the marks when the other extensions change.
  linter(null),
  lintGutter(),
  EditorView.updateListener.of(({ state, docChanged, selectionSet }) => {
    if (docChanged || selectionSet) line.value = state.doc.lineAt(state.selection.main.head).number;
  })
];

const extensions = computed(() => [
  ...fixed,
  config.theme ? carbonDark : carbonLight,
  EditorView.contentAttributes.of({ 'aria-label': label })
]);
const language = computed(() => terminal(colors));
const phrases = computed(() =>
  Object.fromEntries(Object.entries(PHRASES).map(([key, phrase]) => [phrase, t(key)]))
);

/**
 * Finds a problem in the text.
 *
 * @param doc The text, which may be newer than the problem.
 * @param finding The problem.
 * @returns Start and end of the character.
 */
const locate = (doc: Text, finding: Finding) => {
  const found = doc.line(Math.min(Math.max(finding.line, 1), doc.lines));
  // Columns count characters, positions count UTF-16 units.
  const characters = [...found.text];
  const from = found.from + characters.slice(0, finding.column - 1).join('').length;
  return { from, to: from + (characters[finding.column - 1]?.length ?? 0) };
};

/**
 * Moves the cursor to a problem.
 *
 * @param finding The problem.
 */
const goTo = (finding: Finding) => {
  if (!view.value) return;
  const { from } = locate(view.value.state.doc, finding);
  view.value.dispatch({
    selection: { anchor: from },
    effects: EditorView.scrollIntoView(from, { y: 'center' })
  });
  view.value.focus();
};

defineExpose({ goTo });

onMounted(() => {
  view.value = editor.value?.view;
});

watch([view, () => findings], () => {
  if (!view.value) return;
  const { state } = view.value;
  const marks = findings.map((finding): Diagnostic => {
    const { severity, message } = finding;
    return { ...locate(state.doc, finding), severity, message };
  });
  view.value.dispatch(setDiagnostics(state, marks));
});
</script>

<template>
  <code-mirror
    ref="editor"
    v-model="text"
    class="terminal-editor"
    basic
    wrap
    :theme="theme"
    :lang="language"
    :phrases="phrases"
    :extensions="extensions"
  />
</template>

<i18n lang="yaml">
en:
  find: Find
  replace_with: Replace
  next: Next
  previous: Previous
  all: All
  match_case: Match case
  regexp: Regular expression
  by_word: Whole word
  replace: Replace
  replace_all: Replace all
  close: Close
  go_to_line: Go to line
  go: Go
  current_match: current match
  on_line: on line
  replaced_match: replaced match on line $
  replaced_matches: replaced $ matches
  diagnostics: Problems
  no_diagnostics: No problems
ja:
  find: 検索
  replace_with: 置換後の文字列
  next: 次へ
  previous: 前へ
  all: すべて選択
  match_case: 大文字と小文字を区別
  regexp: 正規表現
  by_word: 単語単位
  replace: 置換
  replace_all: すべて置換
  close: 閉じる
  go_to_line: 行へ移動
  go: 移動
  current_match: 現在の一致
  on_line: 行番号
  replaced_match: $行目の一致を置換しました
  replaced_matches: $件を置換しました
  diagnostics: 問題
  no_diagnostics: 問題はありません
</i18n>

<style lang="scss" scoped>
.terminal-editor {
  // With Source Han Mono, characters of all widths line up as in the game. The
  // bundled IBM Plex fonts stand in for it. The theme reads this.
  --cds-code-02-font-family:
    'Source Han Mono', 'Courier Prime', 'IBM Plex Mono', 'IBM Plex Sans JP', monospace;

  min-inline-size: 0;
  block-size: 28rem;
  min-block-size: 12rem;
  overflow: hidden;
  border-block-end: 1px solid var(--cds-border-strong);
  resize: vertical;
}
</style>
