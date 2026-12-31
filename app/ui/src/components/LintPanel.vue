<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';

import Folder16 from '@carbon/icons/es/folder/16.js';
import SpellCheck16 from '@carbon/icons/es/spell-check/16.js';

import { type Finding, useAppCommands } from '@/composables/useAppCommands';
import { useFileSystem } from '@/composables/useFileSystem';
import { useTask } from '@/composables/useTask';

import PathField from './PathField.vue';
import TaskResult from './TaskResult.vue';

const { t, n } = useI18n();
const { selectFolder } = useFileSystem();
const { lintTerminals } = useAppCommands();
const { report, error, reset, run } = useTask<Finding[]>();

/** Path of the folder to check */
const folder = ref('');

/** Findings by file, in the order of the report */
const files = computed(() => {
  const groups: Map<string, Finding[]> = new Map();
  for (const finding of report.value ?? []) {
    const group = groups.get(finding.path);
    if (group) group.push(finding);
    else groups.set(finding.path, [finding]);
  }
  return groups;
});

/** Title of the result, or an empty string without one */
const summary = computed(() => {
  if (!report.value) return '';
  const count = report.value.length;
  return count === 0 ? t('clean') : t('found', { count: n(count) }, count);
});

/** Asks for the folder to check. */
const chooseFolder = async () => {
  const path = await selectFolder();
  if (path === null) return;
  reset();
  folder.value = path;
};

/** Checks the folder. */
const lint = () => run(() => lintTerminals(folder.value));
</script>

<template>
  <div class="panel">
    <p>{{ t('description') }}</p>
    <path-field
      :label="t('folder')"
      :path="folder"
      :button="t('choose_folder')"
      :icon="Folder16"
      @choose="chooseFolder"
    />
    <cds-button class="run" :disabled.prop="!folder" @click="lint">
      {{ t('lint') }}
      <cds-icon slot="icon" :icon.prop="SpellCheck16" />
    </cds-button>
    <task-result
      :error="error"
      :success="summary"
      :kind="report?.length ? 'warning' : 'success'"
      :path="folder"
      :warnings="[]"
    />
    <section v-for="[path, findings] in files" :key="path">
      <h2>{{ path }}</h2>
      <table>
        <tbody>
          <tr v-for="(finding, index) in findings" :key="index">
            <td class="place">{{ finding.line }}:{{ finding.column }}</td>
            <td :class="finding.severity">{{ t(finding.severity) }}</td>
            <td>{{ finding.message }}</td>
          </tr>
        </tbody>
      </table>
    </section>
  </div>
</template>

<i18n lang="yaml">
en:
  description: Find mistakes in the terminals of a split folder. No files are changed.
  folder: Folder to check
  choose_folder: Choose folder
  lint: Check
  clean: No problems found
  found: 'Found {count} problem | Found {count} problems'
  error: Error
  warning: Warning
ja:
  description: 分割したフォルダーのターミナルから、間違いを探します。ファイルは変更しません。
  folder: 検査するフォルダー
  choose_folder: フォルダーを選択
  lint: 検査
  clean: 問題は見つかりませんでした
  found: '問題が{count}件見つかりました'
  error: エラー
  warning: 警告
</i18n>

<style lang="scss" scoped>
@use '@carbon/styles/scss/spacing' as *;
@use '@carbon/styles/scss/type';

h2 {
  @include type.type-style('heading-compact-01');

  overflow-wrap: anywhere;
}

table {
  @include type.type-style('body-01');

  margin-block-start: $spacing-03;
}

td {
  padding: $spacing-02 $spacing-05 $spacing-02 0;
  overflow-wrap: anywhere;
}

.place {
  font-variant-numeric: tabular-nums;
  color: var(--cds-text-secondary);
}

.error,
.warning {
  white-space: nowrap;
}

.error {
  color: var(--cds-text-error);
}
</style>
