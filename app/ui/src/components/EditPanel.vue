<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef, useTemplateRef, watch } from 'vue';
import { useI18n } from 'vue-i18n';

import DocumentExport16 from '@carbon/icons/es/document--export/16.js';
import Document16 from '@carbon/icons/es/document/16.js';
import Save16 from '@carbon/icons/es/save/16.js';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { confirm } from '@tauri-apps/plugin-dialog';

import {
  type Encoding,
  type Finding,
  type Group,
  type OpenedScenario,
  type Picture,
  useAppCommands
} from '@/composables/useAppCommands';
import { extensionFilters, SCENARIO_EXTENSIONS, useFileSystem } from '@/composables/useFileSystem';
import { useTask } from '@/composables/useTask';
import { useTerminalColorStore } from '@/store';

import OptionField from './OptionField.vue';
import PathField from './PathField.vue';
import TaskResult from './TaskResult.vue';
import TerminalEditor from './TerminalEditor.vue';
import TerminalPreview from './TerminalPreview.vue';

/** Values of the encoding list. */
const ENCODINGS = ['auto', 'shift-jis', 'mac-roman', 'utf-8'] as const;
/** Time without typing before the preview changes, in milliseconds. */
const DELAY = 250;

const { t, n, locale } = useI18n();
const { saveFile } = useFileSystem();
const colorStore = useTerminalColorStore();
const { openTerminals, readTerminals, previewTerminals, terminalPicture, saveTerminals } =
  useAppCommands();
const { report: opened, error: openError, run: runOpen } = useTask<OpenedScenario>();
const { report: size, error: saveError, reset: resetSave, run: runSave } = useTask<number>();

/** Path of the opened scenario, or of the file that it was saved to */
const scenario = ref('');
/** Path to save to, or an empty string before the first time */
const destination = ref('');
/** Number of scenarios opened so far */
const openCount = ref(0);
/** Selected encoding */
const encoding = ref<Encoding | 'auto'>('auto');
/** Number of the selected level, or an empty string */
const level = ref('');
/** Current text of each level that has been selected */
const drafts = ref(new Map<string, string>());
/** Text of these levels in the file that was opened or saved last */
const saved = ref(new Map<string, string>());
/** Terminals of these levels that lose something when they are edited */
const incomplete = ref(new Map<string, number[]>());
/** Message of a level that cannot be read, or an empty string */
const levelError = ref('');

/** Problems in the text */
const findings = shallowRef<Finding[]>([]);
/** Groups of the last text without mistakes */
const groups = shallowRef<Group[]>([]);
/** Whether the preview is older than the text, because that has mistakes */
const isOutdated = ref(false);
/** Line of the cursor, counted from 1 */
const cursorLine = ref(1);
/** Pictures by number. Null is for those that the scenario does not have. */
const pictures = ref(new Map<number, { picture: Picture | null; error: string }>());

const editor = useTemplateRef<InstanceType<typeof TerminalEditor>>('editor');

/** Text of the selected level */
const text = computed({
  get: () => drafts.value.get(level.value) ?? '',
  set: value => drafts.value.set(level.value, value)
});

/** Whether the text of the selected level is there to edit */
const isLoaded = computed(() => drafts.value.has(level.value));

/** Whether there is something to save */
const isDirty = computed(() =>
  [...drafts.value].some(([index, draft]) => saved.value.get(index) !== draft)
);

/** Levels for the list. Those with changes have a mark. */
const levels = computed(() =>
  (opened.value?.levels ?? []).map(({ index, name, hasTerminals }) => {
    const value = String(index);
    const isChanged = drafts.value.get(value) !== saved.value.get(value);
    const title = `${isChanged ? '* ' : ''}${index} ${name}`;
    return { value, text: hasTerminals ? title : t('empty_level', { level: title }) };
  })
);

/** The group that the cursor is in */
const group = computed(
  () => groups.value.filter(({ line }) => line <= cursorLine.value).at(-1) ?? groups.value[0]
);

/** Number of the picture that the group shows, or null */
const pictureId = computed(() =>
  group.value && ['LOGON', 'LOGOFF', 'PICT'].includes(group.value.kind)
    ? group.value.argument
    : null
);

/**
 * Asks whether to give up changes, if there are any.
 *
 * @returns Whether to go on.
 */
const mayDiscard = async () =>
  !isDirty.value ||
  (await confirm(t('discard_question'), {
    kind: 'warning',
    okLabel: t('discard'),
    cancelLabel: t('cancel')
  }));

/** Loads the terminals of the selected level once. */
const loadLevel = async () => {
  const index = level.value;
  levelError.value = '';
  cursorLine.value = 1;
  groups.value = [];
  findings.value = [];
  if (index === '' || drafts.value.has(index)) return;
  const source = opened.value;
  try {
    const terminals = await readTerminals(Number(index));
    // Another scenario may have been opened in the meantime.
    if (opened.value !== source) return;
    saved.value.set(index, terminals.text);
    incomplete.value.set(index, terminals.incomplete);
    drafts.value.set(index, terminals.text);
  } catch (reason) {
    if (level.value === index) levelError.value = String(reason);
  }
};

/**
 * Opens a scenario and selects its first level with terminals.
 *
 * @param path Path of the scenario file.
 */
const open = async (path: string) => {
  resetSave();
  level.value = '';
  levelError.value = '';
  drafts.value.clear();
  saved.value.clear();
  incomplete.value.clear();
  pictures.value.clear();
  destination.value = '';
  scenario.value = path;
  await runOpen(() => openTerminals(path, encoding.value === 'auto' ? null : encoding.value));
  openCount.value++;
  const entries = opened.value?.levels ?? [];
  const first = entries.find(entry => entry.hasTerminals) ?? entries[0];
  if (first) level.value = String(first.index);
};

/** Opens the chosen scenario, unless there are changes to keep. */
const chooseScenario = async (path: string) => {
  if (await mayDiscard()) await open(path);
};

/** Opens the scenario again with the selected encoding. */
const changeEncoding = async () => {
  if (scenario.value) await open(scenario.value);
};

/** Saves to the chosen file, and asks for one the first time. */
const save = async () => {
  if (!destination.value) return await saveAs();
  const texts = new Map(drafts.value);
  // Levels that went back to the original are sent, too: the backend still has
  // the text of the last time.
  const edits = [...texts].map(([index, draft]) => ({ level: Number(index), text: draft }));
  await runSave(() => saveTerminals(destination.value, edits));
  if (size.value === null) return;
  saved.value = texts;
  // Another encoding must not open the file without the changes.
  scenario.value = destination.value;
};

/** Asks for the file to save to. The dialog confirms a replacement. */
const saveAs = async () => {
  // Not the plain name, so that the original scenario stays.
  const suggested = scenario.value.replace(/([^\\/])(\.[^.\\/]+)?$/, '$1 edited$2');
  const path = await saveFile({
    defaultPath: destination.value || suggested,
    filters: extensionFilters(SCENARIO_EXTENSIONS)
  });
  if (path === null) return;
  destination.value = path;
  await save();
};

/** Number of the last request for a preview, to ignore older answers */
let request = 0;
let timer: ReturnType<typeof setTimeout> | undefined;

/** Checks the text and shows it. */
const updatePreview = async () => {
  const current = ++request;
  try {
    const preview = await previewTerminals(text.value);
    if (current !== request) return;
    findings.value = preview.findings;
    isOutdated.value = preview.groups === null;
    if (preview.groups) groups.value = preview.groups;
  } catch (reason) {
    if (current === request) levelError.value = String(reason);
  }
};

watch(level, loadLevel);
watch(encoding, changeEncoding);
watch([level, text, isLoaded, locale], ([newLevel], [oldLevel]) => {
  clearTimeout(timer);
  request++;
  if (!isLoaded.value) return;
  resetSave();
  // Typing waits, another level does not.
  timer = setTimeout(updatePreview, newLevel === oldLevel ? DELAY : 0);
});

watch(pictureId, async id => {
  if (id === null || pictures.value.has(id)) return;
  const source = opened.value;
  const entry = { picture: null as Picture | null, error: '' };
  try {
    entry.picture = await terminalPicture(id);
  } catch (reason) {
    entry.error = String(reason);
  }
  if (opened.value === source) pictures.value.set(id, entry);
});

/** Stops asking before the window closes. */
let unlisten: (() => void) | undefined;

onMounted(async () => {
  unlisten = await getCurrentWindow().onCloseRequested(async event => {
    if (!(await mayDiscard())) event.preventDefault();
  });
});
onUnmounted(() => {
  clearTimeout(timer);
  unlisten?.();
});
</script>

<template>
  <div class="panel wide">
    <p>{{ t('description') }}</p>
    <div class="fields">
      <path-field
        :label="t('scenario')"
        :path="scenario"
        :button="t('choose_scenario')"
        :icon="Document16"
        mode="open"
        :extensions="SCENARIO_EXTENSIONS"
        @choose="chooseScenario"
      />
      <option-field
        v-model="encoding"
        :label="t('encoding')"
        :helper="t(isDirty ? 'encoding_locked' : 'encoding_hint')"
        :disabled="isDirty"
        :options="ENCODINGS.map(value => ({ value, text: t(`encodings.${value}`) }))"
      />
    </div>
    <task-result v-if="openError" :error="openError" success="" :path="scenario" :warnings="[]" />

    <template v-if="opened">
      <p v-if="opened.warning" class="note">{{ opened.warning }}</p>
      <!-- A new scenario has other levels, which cds-select only reads once. -->
      <option-field :key="openCount" v-model="level" :label="t('level')" :options="levels" />
      <task-result v-if="levelError" :error="levelError" success="" path="" :warnings="[]" />
      <p v-if="incomplete.get(level)?.length" class="note">
        {{ t('incomplete', { numbers: incomplete.get(level)!.join(', ') }) }}
      </p>
      <div v-if="isLoaded" class="columns">
        <!-- Another level gets a new editor, so that undo stays within the level. -->
        <terminal-editor
          :key="`${openCount}:${level}`"
          ref="editor"
          v-model="text"
          v-model:line="cursorLine"
          :label="t('text')"
          :colors="colorStore.colors"
          :findings="findings"
        />
        <div class="side">
          <terminal-preview
            v-if="group"
            :group="group"
            :encoding="opened.encoding"
            :colors="colorStore.colors"
            :picture="pictures.get(pictureId ?? NaN)?.picture ?? null"
            :picture-error="pictures.get(pictureId ?? NaN)?.error ?? ''"
          />
          <p v-if="isOutdated" class="note">{{ t('outdated') }}</p>
          <ul v-if="findings.length > 0" class="findings">
            <li v-for="(finding, index) in findings" :key="index">
              <button type="button" @click="editor?.goTo(finding)">
                <span class="place">{{ finding.line }}:{{ finding.column }}</span>
                <span :class="finding.severity">{{ t(finding.severity) }}</span>
                <span>{{ finding.message }}</span>
              </button>
            </li>
          </ul>
        </div>
      </div>
      <div class="actions">
        <cds-button :disabled.prop="!isDirty" @click="save">
          {{ t('save') }}
          <cds-icon slot="icon" :icon.prop="Save16" />
        </cds-button>
        <cds-button kind="tertiary" @click="saveAs">
          {{ t('save_as') }}
          <cds-icon slot="icon" :icon.prop="DocumentExport16" />
        </cds-button>
      </div>
      <task-result
        :error="saveError"
        :success="size === null ? '' : t('done', { size: n(size) })"
        :path="destination"
        :warnings="[]"
      />
    </template>
  </div>
</template>

<i18n lang="yaml">
en:
  description: Edit the terminals of a scenario file without splitting it. Everything else in the file stays the same, except for the frame of pictures 614 pixels wide.
  scenario: Scenario file
  choose_scenario: Choose file
  encoding: Text encoding
  encoding_hint: Choose Mac OS Roman for English scenarios.
  encoding_locked: Save your changes before you choose another encoding.
  encodings:
    auto: Detect (Shift_JIS or UTF-8)
    shift-jis: Shift_JIS
    mac-roman: Mac OS Roman
    utf-8: UTF-8
  level: Level
  empty_level: '{level} (no terminals)'
  text: Text of the terminals
  incomplete: 'Editing these terminals loses a part of their style: {numbers}'
  outdated: The preview is updated when the errors are fixed.
  error: Error
  warning: Warning
  save: Save
  save_as: Save as
  done: 'Wrote {size} bytes'
  discard_question: Your changes have not been saved. Discard them?
  discard: Discard
  cancel: Cancel
ja:
  description: シナリオファイルを分割せずに、ターミナルを編集します。幅614ピクセルの画像の枠を除き、ファイルのほかの部分は変わりません。
  scenario: シナリオファイル
  choose_scenario: ファイルを選択
  encoding: 文字コード
  encoding_hint: 英語のシナリオではMac OS Romanを選択してください。
  encoding_locked: 文字コードを変えるには、先に変更を保存してください。
  encodings:
    auto: 自動判別（Shift_JISまたはUTF-8）
    shift-jis: Shift_JIS
    mac-roman: Mac OS Roman
    utf-8: UTF-8
  level: レベル
  empty_level: '{level}（ターミナルなし）'
  text: ターミナルのテキスト
  incomplete: '次のターミナルを編集すると、書式の一部が失われます：{numbers}'
  outdated: プレビューは、エラーを直すと更新されます。
  error: エラー
  warning: 警告
  save: 保存
  save_as: 別名で保存
  done: '{size}バイトを書き出しました'
  discard_question: 変更が保存されていません。破棄しますか？
  discard: 破棄
  cancel: キャンセル
</i18n>

<style lang="scss" scoped>
@use '@carbon/styles/scss/spacing' as *;
@use '@carbon/styles/scss/type';

.fields {
  display: grid;
  gap: $spacing-06;
  max-inline-size: 48rem;
}

.note {
  @include type.type-style('label-01');

  color: var(--cds-text-secondary);
}

.columns {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(min(28rem, 100%), 1fr));
  gap: $spacing-05;
}

.side {
  min-inline-size: 0;
}

.findings {
  max-block-size: 12rem;
  margin-block-start: $spacing-03;
  overflow: auto;

  button {
    @include type.type-style('body-01');

    display: flex;
    gap: $spacing-05;
    inline-size: 100%;
    padding: $spacing-02 $spacing-03;
    border: none;
    background: none;
    color: var(--cds-text-primary);
    text-align: start;
    cursor: pointer;

    &:hover {
      background: var(--cds-layer-hover);
    }

    &:focus-visible {
      outline: 2px solid var(--cds-focus);
      outline-offset: -2px;
    }
  }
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

.actions {
  display: flex;
  gap: $spacing-05;
}
</style>
