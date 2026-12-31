<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';

import DocumentExport16 from '@carbon/icons/es/document--export/16.js';
import Folder16 from '@carbon/icons/es/folder/16.js';
import Merge16 from '@carbon/icons/es/merge/16.js';

import {
  type Encoding,
  type MergeReport,
  type PictureMode,
  useAppCommands
} from '@/composables/useAppCommands';
import { SPLITTABLE_EXTENSIONS } from '@/composables/useFileSystem';
import { useTask } from '@/composables/useTask';

import OptionField from './OptionField.vue';
import PathField from './PathField.vue';
import TaskResult from './TaskResult.vue';

/** Values of the encoding list. The games do not read UTF-8 yet. */
const ENCODINGS = ['auto', 'shift-jis', 'mac-roman'] as const;

/** Values of the picture list. */
const PICTURES = ['auto', 'legacy', 'embed'] as const;

const { t, n } = useI18n();
const { mergeScenario } = useAppCommands();
const { report, error, reset, run } = useTask<MergeReport>();

/** Path of the folder to merge */
const folder = ref('');
/** Path of the scenario file to write */
const scenario = ref('');
/** Selected encoding */
const encoding = ref<Encoding | 'auto'>('auto');
/** Selected way to store pictures */
const pictures = ref<PictureMode | 'auto'>('auto');

/** Path that the dialog for the destination starts with */
const suggestion = computed(() => {
  if (scenario.value) return scenario.value;
  // Not the plain name, which is often the original scenario.
  return folder.value ? `${folder.value} merged.sceA` : undefined;
});

/** Takes the chosen folder to merge. */
const chooseFolder = (path: string) => {
  reset();
  // Do not replace the scenario of another folder.
  if (path !== folder.value) scenario.value = '';
  folder.value = path;
};

/** Takes the chosen file to write. The dialog has confirmed a replacement. */
const chooseScenario = (path: string) => {
  reset();
  scenario.value = path;
};

/** Merges the folder. */
const merge = () =>
  run(() =>
    mergeScenario(
      folder.value,
      scenario.value,
      encoding.value === 'auto' ? null : encoding.value,
      pictures.value === 'auto' ? null : pictures.value
    )
  );
</script>

<template>
  <div class="panel">
    <p>{{ t('description') }}</p>
    <path-field
      :label="t('folder')"
      :path="folder"
      :button="t('choose_folder')"
      :icon="Folder16"
      mode="folder"
      @choose="chooseFolder"
    />
    <path-field
      :label="t('scenario')"
      :path="scenario"
      :button="t('choose_scenario')"
      :icon="DocumentExport16"
      mode="save"
      :extensions="SPLITTABLE_EXTENSIONS"
      :suggestion="suggestion"
      :helper="t('scenario_hint')"
      @choose="chooseScenario"
    />
    <option-field
      v-model="encoding"
      :label="t('encoding')"
      :options="ENCODINGS.map(value => ({ value, text: t(`encodings.${value}`) }))"
    />
    <option-field
      v-model="pictures"
      :label="t('pictures')"
      :helper="t(`picture_hints.${pictures}`)"
      :options="PICTURES.map(value => ({ value, text: t(`picture_modes.${value}`) }))"
    />
    <cds-button class="run" :disabled.prop="!folder || !scenario" @click="merge">
      {{ t('merge') }}
      <cds-icon slot="icon" :icon.prop="Merge16" />
    </cds-button>
    <task-result
      :error="error"
      :success="report ? t('done', { size: n(report.size) }) : ''"
      :path="scenario"
      :warnings="report?.warnings ?? []"
    />
  </div>
</template>

<i18n lang="yaml">
en:
  description: Merge a folder made by a split into a scenario file.
  folder: Folder to merge
  choose_folder: Choose folder
  scenario: Destination file
  choose_scenario: Choose destination
  scenario_hint: Keep the original scenario, and save under another name.
  encoding: Text encoding
  encodings:
    auto: As in the folder (atque.toml)
    shift-jis: Shift_JIS
    mac-roman: Mac OS Roman
  pictures: PNG pictures
  picture_modes:
    auto: As in the folder (atque.toml)
    legacy: Convert to PICT
    embed: Embed as PNG
  picture_hints:
    auto: Pictures that you did not change keep their original format.
    legacy: Every version of the game can show them.
    embed: Only Aleph One can show them.
  merge: Merge
  done: 'Wrote {size} bytes'
ja:
  description: 分割したフォルダーを、シナリオファイルに結合します。
  folder: 結合するフォルダー
  choose_folder: フォルダーを選択
  scenario: 保存先のファイル
  choose_scenario: 保存先を選択
  scenario_hint: 元のシナリオは残し、別の名前で保存してください。
  encoding: 文字コード
  encodings:
    auto: フォルダーの設定に従う（atque.toml）
    shift-jis: Shift_JIS
    mac-roman: Mac OS Roman
  pictures: PNG画像
  picture_modes:
    auto: フォルダーの設定に従う（atque.toml）
    legacy: PICTに変換
    embed: PNGのまま埋め込み
  picture_hints:
    auto: 変更していない画像は元の形式のままです。
    legacy: どのバージョンのゲームでも表示できます。
    embed: Aleph Oneでしか表示できません。
  merge: 結合
  done: '{size}バイトを書き出しました'
</i18n>
