<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';

import DocumentImport16 from '@carbon/icons/es/document--import/16.js';

import OptionField from '@/components/OptionField.vue';
import { useFileSystem } from '@/composables/useFileSystem';
import { useTerminalColorStore } from '@/store';

import type { ColorScheme } from '@/composables/useAppCommands';

/** Values of the list of color sets. */
const SCHEMES = ['marathon', 'rubicon', 'custom'] as const;

/** Dialog visibility */
const open = defineModel<boolean>('open', { required: true });

const { t } = useI18n();
const { selectFiles } = useFileSystem();
const store = useTerminalColorStore();

/** Selected set of colors */
const scheme = computed({
  get: () => store.scheme,
  set: (value: ColorScheme) => void store.setScheme(value)
});

/** Result of the last import, or null */
const notice = ref<{ kind: 'success' | 'warning' | 'error'; text: string } | null>(null);

watch(open, () => (notice.value = null));

/** Asks for an MML file and takes its colors. */
const importMml = async () => {
  const path = await selectFiles({ filters: [{ name: 'MML', extensions: ['mml'] }] });
  if (typeof path !== 'string') return;
  try {
    notice.value = (await store.importMml(path))
      ? { kind: 'success', text: t('imported') }
      : { kind: 'warning', text: t('no_colors') };
  } catch (reason) {
    notice.value = { kind: 'error', text: String(reason) };
  }
};
</script>

<template>
  <cds-modal
    size="sm"
    :open.prop="open"
    :aria-label="t('settings')"
    @cds-modal-closed="open = false"
  >
    <cds-modal-header>
      <cds-modal-close-button :close-button-label="t('close')" />
      <cds-modal-heading>{{ t('settings') }}</cds-modal-heading>
    </cds-modal-header>
    <cds-modal-body>
      <div class="settings">
        <option-field
          v-model="scheme"
          :label="t('colors')"
          :helper="t('colors_hint')"
          :options="SCHEMES.map(value => ({ value, text: t(`schemes.${value}`) }))"
        />
        <div class="colors" role="group" :aria-label="t('colors')">
          <label v-for="(color, index) in store.colors" :key="index">
            <input
              type="color"
              :value="color"
              :disabled="scheme !== 'custom'"
              @change="store.setColor(index, ($event.target as HTMLInputElement).value)"
            />
            <code>$C{{ index }}</code>
          </label>
        </div>
        <div>
          <cds-button kind="tertiary" size="md" @click="importMml">
            {{ t('import') }}
            <cds-icon slot="icon" :icon.prop="DocumentImport16" />
          </cds-button>
          <p class="hint">{{ t('import_hint') }}</p>
        </div>
        <cds-inline-notification
          v-if="store.error"
          open
          hide-close-button
          kind="error"
          :title="t('file_error')"
          :subtitle="store.error"
        />
        <cds-inline-notification
          v-if="notice"
          :key="notice.text"
          open
          hide-close-button
          :kind="notice.kind"
          :subtitle="notice.text"
        />
      </div>
    </cds-modal-body>
    <cds-modal-footer>
      <cds-modal-footer-button data-modal-primary-focus @click="open = false">
        {{ t('close') }}
      </cds-modal-footer-button>
    </cds-modal-footer>
  </cds-modal>
</template>

<i18n lang="yaml">
en:
  settings: Settings
  close: Close
  colors: Terminal text colors
  colors_hint: Used in the editor and the preview. Scenario files do not change.
  schemes:
    marathon: Marathon
    rubicon: Marathon RubiconX
    custom: Custom
  import: Import from MML
  import_hint: Replaces the current colors with those that the file sets, and saves them as Custom.
  imported: Imported the colors.
  no_colors: The file does not set any terminal text colors.
  file_error: There is a problem with the settings file
ja:
  settings: 設定
  close: 閉じる
  colors: ターミナルの文字色
  colors_hint: 編集画面とプレビューで使います。シナリオファイルは変わりません。
  schemes:
    marathon: Marathon
    rubicon: Marathon RubiconX
    custom: カスタム
  import: MMLから読み込む
  import_hint: 今の色のうち、ファイルに指定がある色を置き換え、カスタムとして保存します。
  imported: 色を読み込みました。
  no_colors: ファイルにターミナルの文字色の指定がありません。
  file_error: 設定ファイルに問題があります
</i18n>

<style lang="scss" scoped>
@use '@carbon/styles/scss/spacing' as *;
@use '@carbon/styles/scss/type';

.settings {
  display: grid;
  gap: $spacing-06;
}

.colors {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: $spacing-05;

  label {
    display: grid;
    gap: $spacing-02;
    justify-items: center;
  }

  input {
    box-sizing: border-box;
    inline-size: 100%;
    block-size: $spacing-08;
    padding: $spacing-01;
    cursor: pointer;
    background: var(--cds-field);
    border: 1px solid var(--cds-border-strong);

    &:focus-visible {
      outline: 2px solid var(--cds-focus);
    }

    &:disabled {
      cursor: not-allowed;
      border-color: var(--cds-border-subtle);
    }
  }

  code {
    @include type.type-style('code-01');
  }
}

.hint {
  @include type.type-style('helper-text-01');

  margin-block-start: $spacing-03;
  color: var(--cds-text-helper);
}
</style>
