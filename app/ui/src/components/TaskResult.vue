<script setup lang="ts">
import { useI18n } from 'vue-i18n';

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
  /** Messages about data that needs attention. */
  warnings: string[];
}>();

const { t } = useI18n();
</script>

<template>
  <div class="result" aria-live="polite">
    <cds-inline-notification
      v-if="error"
      open
      hide-close-button
      kind="error"
      :title="t('failed')"
      :subtitle="error"
    />
    <template v-else-if="success">
      <cds-inline-notification
        open
        hide-close-button
        :kind="kind"
        :title="success"
        :subtitle="path"
      />
      <section v-if="warnings.length > 0">
        <h2>{{ t('warnings', { count: warnings.length }, warnings.length) }}</h2>
        <ul>
          <li v-for="(warning, index) in warnings" :key="index">{{ warning }}</li>
        </ul>
      </section>
    </template>
  </div>
</template>

<i18n lang="yaml">
en:
  failed: Could not finish
  warnings: '{count} warning | {count} warnings'
ja:
  failed: 処理できませんでした
  warnings: '警告{count}件'
</i18n>

<style lang="scss" scoped>
@use '@carbon/styles/scss/spacing' as *;
@use '@carbon/styles/scss/type';

cds-inline-notification {
  max-inline-size: none;
  overflow-wrap: anywhere;
}

section {
  margin-block-start: $spacing-05;
}

h2 {
  @include type.type-style('heading-compact-01');
}

ul {
  @include type.type-style('body-01');

  max-block-size: 40vh;
  margin-block-start: $spacing-03;
  overflow: auto;
  overflow-wrap: anywhere;
}

li + li {
  margin-block-start: $spacing-02;
}
</style>
