<script setup lang="ts">
import { useI18n } from 'vue-i18n';

import Branch16 from '@carbon/icons/es/branch/16.js';
import Edit16 from '@carbon/icons/es/edit/16.js';
import Merge16 from '@carbon/icons/es/merge/16.js';
import SpellCheck16 from '@carbon/icons/es/spell-check/16.js';

import EditPanel from './EditPanel.vue';
import LintPanel from './LintPanel.vue';
import MergePanel from './MergePanel.vue';
import SplitPanel from './SplitPanel.vue';

const { t } = useI18n();
</script>

<template>
  <!-- cds-tabs shows and hides the panels by the id in `target`. -->
  <cds-tabs value="split">
    <cds-tab id="tab-split" value="split" target="panel-split">
      <span class="tab"><cds-icon :icon.prop="Branch16" />{{ t('split') }}</span>
    </cds-tab>
    <cds-tab id="tab-merge" value="merge" target="panel-merge">
      <span class="tab"><cds-icon :icon.prop="Merge16" />{{ t('merge') }}</span>
    </cds-tab>
    <cds-tab id="tab-edit" value="edit" target="panel-edit">
      <span class="tab"><cds-icon :icon.prop="Edit16" />{{ t('edit') }}</span>
    </cds-tab>
    <cds-tab id="tab-lint" value="lint" target="panel-lint">
      <span class="tab"><cds-icon :icon.prop="SpellCheck16" />{{ t('lint') }}</span>
    </cds-tab>
  </cds-tabs>
  <div id="panel-split" role="tabpanel" aria-labelledby="tab-split">
    <split-panel />
  </div>
  <div id="panel-merge" hidden role="tabpanel" aria-labelledby="tab-merge">
    <merge-panel />
  </div>
  <div id="panel-edit" hidden role="tabpanel" aria-labelledby="tab-edit">
    <edit-panel />
  </div>
  <div id="panel-lint" hidden role="tabpanel" aria-labelledby="tab-lint">
    <lint-panel />
  </div>
</template>

<i18n lang="yaml">
en:
  split: Split
  merge: Merge
  edit: Edit terminals
  lint: Check terminals
ja:
  split: 分割
  merge: 結合
  edit: ターミナルの編集
  lint: ターミナルの検査
</i18n>

<style lang="scss" scoped>
@use '@carbon/styles/scss/spacing' as *;
@use '@carbon/styles/scss/type';

.tab {
  display: inline-flex;
  gap: $spacing-03;
  align-items: center;

  cds-icon {
    display: flex;
  }
}

// Shared by all panels.
:deep(.panel) {
  @include type.type-style('body-01');

  display: grid;
  gap: $spacing-06;
  max-inline-size: 48rem;
  padding-block-start: $spacing-06;

  &.wide {
    max-inline-size: none;
  }

  > .run {
    justify-self: start;
  }
}
</style>
