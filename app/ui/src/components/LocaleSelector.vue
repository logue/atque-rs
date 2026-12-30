<script setup lang="ts">
/** Language selector */
import { useI18n } from 'vue-i18n';

import Translate20 from '@carbon/icons/es/translate/20.js';

import { useConfigStore } from '@/store';

/** vue i18n */
const { t, availableLocales } = useI18n();
/** Config store */
const configStore = useConfigStore();
</script>

<template>
  <!-- `lg` matches the size of the other header actions. -->
  <cds-overflow-menu
    enable-v12-overflowmenu
    align="bottom"
    menu-alignment="bottom-end"
    size="lg"
    :label="t('locale')"
  >
    <cds-icon slot="icon" :icon.prop="Translate20" :size.prop="20" />
    <cds-menu :label="t('locale')">
      <cds-menu-item-radio-group :label="t('locale')">
        <cds-menu-item
          v-for="lang in availableLocales"
          :key="lang"
          :label="t(lang)"
          :aria-checked="configStore.locale === lang"
          @click="configStore.setLocale(lang)"
        />
      </cds-menu-item-radio-group>
    </cds-menu>
  </cds-overflow-menu>
</template>

<i18n lang="yaml">
en:
  locale: Locale
  en: 🇺🇸 English
  ja: 🇯🇵 Japanese
ja:
  locale: 言語
  en: 🇺🇸 英語
  ja: 🇯🇵 日本語
</i18n>
