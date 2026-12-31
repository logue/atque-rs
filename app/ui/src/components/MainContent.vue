<script setup lang="ts">
import { useI18n } from 'vue-i18n';

import LintPanel from './LintPanel.vue';
import MergePanel from './MergePanel.vue';
import SplitPanel from './SplitPanel.vue';

const { t } = useI18n();
</script>

<template>
  <!-- cds-tabs shows and hides the panels by the id in `target`. -->
  <cds-tabs value="split">
    <cds-tab id="tab-split" value="split" target="panel-split">{{ t('split') }}</cds-tab>
    <cds-tab id="tab-merge" value="merge" target="panel-merge">{{ t('merge') }}</cds-tab>
    <cds-tab id="tab-lint" value="lint" target="panel-lint">{{ t('lint') }}</cds-tab>
  </cds-tabs>
  <div id="panel-split" role="tabpanel" aria-labelledby="tab-split">
    <split-panel />
  </div>
  <div id="panel-merge" role="tabpanel" aria-labelledby="tab-merge" hidden>
    <merge-panel />
  </div>
  <div id="panel-lint" role="tabpanel" aria-labelledby="tab-lint" hidden>
    <lint-panel />
  </div>
</template>

<i18n lang="yaml">
en:
  split: Split
  merge: Merge
  lint: Check terminals
ja:
  split: 分割
  merge: 結合
  lint: ターミナルの検査
</i18n>

<style lang="scss" scoped>
@use '@carbon/styles/scss/spacing' as *;
@use '@carbon/styles/scss/type';

// Shared by all panels.
:deep(.panel) {
  @include type.type-style('body-01');

  display: grid;
  gap: $spacing-06;
  max-inline-size: 48rem;
  padding-block-start: $spacing-06;

  > .run {
    justify-self: start;
  }
}
</style>
