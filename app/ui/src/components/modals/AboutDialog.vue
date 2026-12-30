<script setup lang="ts">
import { useI18n } from 'vue-i18n';

import { openUrl } from '@tauri-apps/plugin-opener';

import Meta from '@/types/Meta';

/** Dialog visibility */
const open = defineModel<boolean>('open', { required: true });

const { t } = useI18n();

const APP_NAME = import.meta.env.PUBLIC_APP_NAME || 'My App';
const PROJECT_SITE = import.meta.env.PUBLIC_PROJECT_URL || 'https://github.com/logue/atque-rs';
</script>

<template>
  <cds-modal
    size="xs"
    :open.prop="open"
    :aria-label="t('about_title')"
    @cds-modal-closed="open = false"
  >
    <cds-modal-header>
      <cds-modal-close-button :close-button-label="t('close')" />
      <cds-modal-heading>{{ t('about_title') }}</cds-modal-heading>
    </cds-modal-header>
    <cds-modal-body>
      <h2 class="app-name">{{ APP_NAME }}</h2>
      <p>
        <i18n-t keypath="version" scope="parent">
          <template #version>
            <var>{{ Meta.version }}</var>
          </template>
        </i18n-t>
        <br />
        <small>
          <i18n-t keypath="build" scope="parent">
            <template #date>
              <var>{{ Meta.date }}</var>
            </template>
          </i18n-t>
        </small>
      </p>
      <p>
        <cds-link :href="PROJECT_SITE" @click.prevent="openUrl(PROJECT_SITE)">
          {{ PROJECT_SITE }}
        </cds-link>
      </p>
    </cds-modal-body>
    <cds-modal-footer>
      <cds-modal-footer-button data-modal-primary-focus @click="open = false">
        {{ t('ok') }}
      </cds-modal-footer-button>
    </cds-modal-footer>
  </cds-modal>
</template>

<i18n lang="yaml">
en:
  about_title: About this application
  build: 'Build: {date}'
  close: Close
  ok: OK
  version: 'Version {version}'
ja:
  about_title: このアプリケーションについて
  build: 'ビルド日時: {date}'
  close: 閉じる
  ok: OK
  version: 'バージョン{version}'
</i18n>

<style lang="scss" scoped>
@use '@carbon/styles/scss/spacing' as *;
@use '@carbon/styles/scss/type';

.app-name {
  @include type.type-style('heading-03');
}

p {
  margin-block-start: $spacing-05;
}
</style>
