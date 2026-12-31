<script setup lang="ts">
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';

import Branch16 from '@carbon/icons/es/branch/16.js';
import Document16 from '@carbon/icons/es/document/16.js';
import Folder16 from '@carbon/icons/es/folder/16.js';

import { type Encoding, type SplitReport, useAppCommands } from '@/composables/useAppCommands';
import { useFileSystem } from '@/composables/useFileSystem';
import { useTask } from '@/composables/useTask';

import OptionField from './OptionField.vue';
import PathField from './PathField.vue';
import TaskResult from './TaskResult.vue';

/** Values of the encoding list. */
const ENCODINGS = ['auto', 'shift-jis', 'mac-roman', 'utf-8'] as const;

const { t, n } = useI18n();
const { selectFiles, selectFolder } = useFileSystem();
const { splitScenario } = useAppCommands();
const { report, error, reset, run } = useTask<SplitReport>();

/** Path of the scenario file */
const scenario = ref('');
/** Path of the folder to write */
const folder = ref('');
/** Selected encoding */
const encoding = ref<Encoding | 'auto'>('auto');

/** Asks for the scenario, and suggests a folder next to it. */
const chooseScenario = async () => {
  const path = await selectFiles();
  if (typeof path !== 'string') return;
  reset();
  scenario.value = path;
  const stem = path.replace(/(?<=[^\\/])\.[^.\\/]+$/, '');
  // A file without an extension already has the name.
  folder.value = stem === path ? `${path} Files` : stem;
};

/** Asks for the folder to write. */
const chooseFolder = async () => {
  const path = await selectFolder();
  if (path === null) return;
  reset();
  folder.value = path;
};

/** Splits the scenario. */
const split = () =>
  run(() =>
    splitScenario(scenario.value, folder.value, encoding.value === 'auto' ? null : encoding.value)
  );
</script>

<template>
  <div class="panel">
    <p>{{ t('description') }}</p>
    <path-field
      :label="t('scenario')"
      :path="scenario"
      :button="t('choose_scenario')"
      :icon="Document16"
      @choose="chooseScenario"
    />
    <path-field
      :label="t('folder')"
      :path="folder"
      :button="t('choose_folder')"
      :icon="Folder16"
      :helper="t('folder_hint')"
      @choose="chooseFolder"
    />
    <option-field
      v-model="encoding"
      :label="t('encoding')"
      :helper="t('encoding_hint')"
      :options="ENCODINGS.map(value => ({ value, text: t(`encodings.${value}`) }))"
    />
    <cds-button class="run" :disabled.prop="!scenario || !folder" @click="split">
      {{ t('split') }}
      <cds-icon slot="icon" :icon.prop="Branch16" />
    </cds-button>
    <task-result
      :error="error"
      :success="report ? t('done', { count: n(report.count) }, report.count) : ''"
      :path="folder"
      :warnings="report?.warnings ?? []"
    />
  </div>
</template>

<i18n lang="yaml">
en:
  description: Split a scenario or images file into a folder of files that you can edit.
  scenario: Scenario file
  choose_scenario: Choose file
  folder: Destination folder
  choose_folder: Choose folder
  folder_hint: Must be a new or empty folder.
  encoding: Text encoding
  encoding_hint: Choose Mac OS Roman for English scenarios.
  encodings:
    auto: Detect (Shift_JIS or UTF-8)
    shift-jis: Shift_JIS
    mac-roman: Mac OS Roman
    utf-8: UTF-8
  split: Split
  done: 'Wrote {count} file | Wrote {count} files'
ja:
  description: シナリオやImagesファイルを、編集できるファイルのフォルダーに分割します。
  scenario: シナリオファイル
  choose_scenario: ファイルを選択
  folder: 出力先フォルダー
  choose_folder: フォルダーを選択
  folder_hint: 新しいフォルダーか空のフォルダーを指定してください。
  encoding: 文字コード
  encoding_hint: 英語のシナリオではMac OS Romanを選択してください。
  encodings:
    auto: 自動判別（Shift_JISまたはUTF-8）
    shift-jis: Shift_JIS
    mac-roman: Mac OS Roman
    utf-8: UTF-8
  split: 分割
  done: '{count}個のファイルを書き出しました'
</i18n>
