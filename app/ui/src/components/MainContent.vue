<script setup lang="ts">
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';

import Send16 from '@carbon/icons/es/send--alt/16.js';

import { useAppCommands } from '@/composables/useAppCommands';
import { useNotification } from '@/composables/useNotification';
import { useGlobalStore } from '@/store';

/** Keys of `main.features` shown in the feature list. */
const FEATURES = ['vue3', 'typescript', 'carbon', 'pinia', 'i18n', 'rstack'] as const;

/** Keys of `main.quickstart` shown in the quick start list. */
const STEPS = ['step1', 'step2', 'step3', 'step4', 'step5'] as const;

const { t } = useI18n();
// Notification titles live in the global locale files.
const { t: globalT } = useI18n({ useScope: 'global' });

const globalStore = useGlobalStore();
const notification = useNotification(globalT);
const appCommands = useAppCommands();

const inputText = ref('');
const outputText = ref('');
const appVersion = ref('');

/** Sends the input to the backend and shows the result. */
const handleProcess = async () => {
  if (!inputText.value) {
    globalStore.setMessage(t('main.error.empty_input'), 'error');
    return;
  }

  globalStore.setLoading(true);

  try {
    outputText.value = await appCommands.echoMessage(inputText.value);
    globalStore.setMessage(t('main.message.success'), 'success');
    void notification.success(t('main.message.success'));
  } catch (error) {
    globalStore.setMessage(t('main.error.failed', { reason: String(error) }), 'error');
  } finally {
    globalStore.setLoading(false);
  }
};

/** Loads the application version from the backend. */
const loadVersion = async () => {
  try {
    appVersion.value = await appCommands.getAppVersion();
  } catch (error) {
    console.error('Failed to get version:', error);
  }
};

void loadVersion();
</script>

<template>
  <div class="content">
    <cds-tile class="wide">
      <h2>{{ t('main.title') }}</h2>
      <p v-if="appVersion" class="version">
        {{ t('main.version', { version: appVersion }) }}
      </p>
      <p>{{ t('main.description') }}</p>

      <cds-textarea
        v-model="inputText"
        :placeholder="t('main.input.placeholder')"
        :label="t('main.input.label')"
        :rows.prop="4"
      />
      <cds-button @click="handleProcess">
        {{ t('main.button.process') }}
        <cds-icon slot="icon" :icon.prop="Send16" />
      </cds-button>
      <cds-textarea
        :value.prop="outputText"
        readonly
        :label="t('main.output.label')"
        :rows.prop="4"
      />
    </cds-tile>

    <cds-tile>
      <h2>{{ t('main.features.title') }}</h2>
      <cds-unordered-list>
        <cds-list-item v-for="feature in FEATURES" :key="feature">
          {{ t(`main.features.${feature}`) }}
        </cds-list-item>
      </cds-unordered-list>
    </cds-tile>

    <cds-tile>
      <h2>{{ t('main.quickstart.title') }}</h2>
      <ol>
        <li v-for="step in STEPS" :key="step">
          {{ t(`main.quickstart.${step}`) }}
        </li>
      </ol>
    </cds-tile>
  </div>
</template>

<i18n lang="yaml">
en:
  main:
    title: 'Sample Application'
    version: 'Version: {version}'
    description: 'This is a template application built with Tauri v2 and Vue 3. Replace this content with your own application logic.'
    input:
      label: 'Input Text'
      placeholder: 'Enter some text to echo...'
    output:
      label: 'Output'
    button:
      process: 'Process'
    message:
      success: 'Processed successfully'
    error:
      failed: 'Error: {reason}'
      empty_input: 'Please enter some text'
    features:
      title: 'Features'
      vue3: 'Vue 3 Composition API'
      typescript: 'TypeScript Support'
      carbon: 'Carbon Design System'
      pinia: 'Pinia State Management'
      i18n: 'Vue I18n Multi-language'
      rstack: 'Rstack Fast Build'
    quickstart:
      title: 'Quick Start'
      step1: '1. Customize MainContent.vue'
      step2: '2. Add Tauri commands in command.rs'
      step3: '3. Create composables for your logic'
      step4: '4. Add stores for state management'
      step5: '5. Update i18n translations'

ja:
  main:
    title: 'サンプルアプリケーション'
    version: 'バージョン：{version}'
    description: 'これはTauri v2とVue 3で構築されたテンプレートアプリケーションです。このコンテンツを独自のアプリケーションロジックに置き換えてください。'
    input:
      label: '入力テキスト'
      placeholder: 'エコーするテキストを入力してください...'
    output:
      label: '出力'
    button:
      process: '処理'
    message:
      success: '正常に処理されました'
    error:
      failed: 'エラー：{reason}'
      empty_input: 'テキストを入力してください'
    features:
      title: '機能'
      vue3: 'Vue 3 Composition API'
      typescript: 'TypeScriptサポート'
      carbon: 'Carbon Design System'
      pinia: 'Pinia状態管理'
      i18n: 'Vue I18n多言語対応'
      rstack: 'Rstack高速ビルド'
    quickstart:
      title: 'クイックスタート'
      step1: '1. MainContent.vueをカスタマイズ'
      step2: '2. command.rsにTauriコマンドを追加'
      step3: '3. ロジック用のcomposablesを作成'
      step4: '4. 状態管理用のstoreを追加'
      step5: '5. i18n翻訳を更新'
</i18n>

<style lang="scss" scoped>
@use '@carbon/styles/scss/breakpoint' as *;
@use '@carbon/styles/scss/spacing' as *;
@use '@carbon/styles/scss/type';

.content {
  display: grid;
  gap: $spacing-05;

  @include breakpoint('md') {
    grid-template-columns: 1fr 1fr;
  }
}

.wide {
  grid-column: 1 / -1;

  > * + * {
    margin-block-start: $spacing-05;
  }

  > .version {
    margin-block-start: $spacing-02;
    color: var(--cds-text-secondary);
  }
}

h2 {
  @include type.type-style('heading-03');
}

cds-unordered-list,
ol {
  @include type.type-style('body-01');

  margin-block-start: $spacing-05;
}

cds-unordered-list {
  margin-inline-start: $spacing-05;
}

li + li {
  margin-block-start: $spacing-02;
}
</style>
