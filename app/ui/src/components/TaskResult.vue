<script setup lang="ts">
import { useI18n } from 'vue-i18n';

import type { Notice } from '@/composables/useAppCommands';

/** Shown in a column that does not apply. */
const NONE = '–';

/** Shows how a task ended. */
const { kind = 'success' } = defineProps<{
  /** Message of a failure, or an empty string. */
  error: string;
  /** Title of a success, or an empty string. */
  success: string;
  /** Look of the title; a check that found something is no clear success. */
  kind?: 'success' | 'warning';
  /** Path that was written or checked. */
  path: string;
  /** Notes about data that needs attention. */
  warnings: Notice[];
}>();

const { t } = useI18n();
</script>

<template>
  <div class="result" aria-live="polite">
    <cds-inline-notification
      v-if="error"
      :title="t('failed')"
      open
      hide-close-button
      kind="error"
      :subtitle="error"
    />
    <template v-else-if="success">
      <cds-inline-notification
        :title="success"
        open
        hide-close-button
        :kind="kind"
        :subtitle="path"
      />
      <cds-card v-if="warnings.length > 0">
        <cds-card-header>
          <cds-card-title>
            {{ t('warnings', { count: warnings.length }, warnings.length) }}
          </cds-card-title>
        </cds-card-header>
        <cds-card-body>
          <cds-structured-list condensed>
            <cds-structured-list-head>
              <cds-structured-list-header-row>
                <cds-structured-list-header-cell>{{ t('level') }}</cds-structured-list-header-cell>
                <cds-structured-list-header-cell>
                  {{ t('level_name') }}
                </cds-structured-list-header-cell>
                <cds-structured-list-header-cell>{{ t('file') }}</cds-structured-list-header-cell>
                <cds-structured-list-header-cell>
                  {{ t('message') }}
                </cds-structured-list-header-cell>
              </cds-structured-list-header-row>
            </cds-structured-list-head>
            <cds-structured-list-body>
              <cds-structured-list-row v-for="(warning, index) in warnings" :key="index">
                <cds-structured-list-cell>{{ warning.level ?? NONE }}</cds-structured-list-cell>
                <cds-structured-list-cell>{{ warning.levelName ?? NONE }}</cds-structured-list-cell>
                <cds-structured-list-cell>{{ warning.file ?? NONE }}</cds-structured-list-cell>
                <cds-structured-list-cell>{{ warning.message }}</cds-structured-list-cell>
              </cds-structured-list-row>
            </cds-structured-list-body>
          </cds-structured-list>
        </cds-card-body>
      </cds-card>
    </template>
  </div>
</template>

<i18n lang="yaml">
en:
  failed: Could not finish
  warnings: '{count} warning | {count} warnings'
  level: Level
  level_name: Level name
  file: File
  message: Details
ja:
  failed: 処理できませんでした
  warnings: '警告{count}件'
  level: レベル
  level_name: レベル名
  file: 対象ファイル
  message: 内容
</i18n>

<style lang="scss" scoped>
@use '@carbon/styles/scss/spacing' as *;

cds-inline-notification {
  max-inline-size: none;
  overflow-wrap: anywhere;
}

cds-card {
  margin-block-start: $spacing-05;
}

cds-structured-list-header-cell {
  white-space: nowrap;
}

cds-structured-list-cell {
  overflow-wrap: anywhere;
}
</style>
