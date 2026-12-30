<script setup lang="ts">
import { useI18n } from 'vue-i18n';

/** Dialog visibility */
const open = defineModel<boolean>('open', { required: true });

const { t } = useI18n();
</script>

<template>
  <cds-modal
    size="lg"
    prevent-close-on-click-outside
    :open.prop="open"
    :aria-label="t('settings')"
    @cds-modal-closed="open = false"
  >
    <cds-modal-header>
      <cds-modal-close-button :close-button-label="t('close')" />
      <cds-modal-heading>{{ t('settings') }}</cds-modal-heading>
    </cds-modal-header>
    <cds-modal-body>
      <cds-tabs value="common">
        <cds-tab id="settings-tab-common" value="common" target="settings-common">
          {{ t('common_options') }}
        </cds-tab>
        <!-- Add a cds-tab and a matching panel for each settings category. -->
      </cds-tabs>
      <div
        id="settings-common"
        class="settings-panel"
        role="tabpanel"
        aria-labelledby="settings-tab-common"
      >
        <p>{{ t('placeholder') }}</p>
      </div>
    </cds-modal-body>
  </cds-modal>
</template>

<i18n lang="yaml">
en:
  close: Close
  common_options: Common Options
  placeholder: Here you can add common settings for your application.
  settings: Settings
ja:
  close: 閉じる
  common_options: 共通設定
  placeholder: ここにアプリケーションの共通設定を追加してください。
  settings: 設定
</i18n>

<style lang="scss" scoped>
@use '@carbon/styles/scss/spacing' as *;

.settings-panel {
  min-block-size: 40vh;
  padding: $spacing-05;
}
</style>
