<script setup lang="ts">
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';

import Asleep20 from '@carbon/icons/es/asleep/20.js';
import Information20 from '@carbon/icons/es/information/20.js';
import Light20 from '@carbon/icons/es/light/20.js';
import Settings20 from '@carbon/icons/es/settings/20.js';

import { useConfigStore } from '@/store';

import LocaleSelector from './LocaleSelector.vue';
import AboutDialog from './modals/AboutDialog.vue';
import SettingsDialog from './modals/SettingsDialog.vue';

const { t } = useI18n();
/** Config Store */
const configStore = useConfigStore();

/** About dialog visibility */
const aboutOpen = ref(false);
/** Settings dialog visibility */
const settingsOpen = ref(false);
</script>

<template>
  <div class="actions">
    <!-- About -->
    <cds-header-global-action :tooltip-text="t('about')" @click="aboutOpen = true">
      <cds-icon slot="icon" :icon.prop="Information20" :size.prop="20" />
    </cds-header-global-action>
    <!-- Locale Menu -->
    <locale-selector />
    <!-- Toggle Dark mode -->
    <cds-header-global-action
      :tooltip-text="t('toggle_dark_mode_btn')"
      @click="configStore.toggleTheme()"
    >
      <cds-icon slot="icon" :icon.prop="configStore.theme ? Light20 : Asleep20" :size.prop="20" />
    </cds-header-global-action>
    <!-- Settings -->
    <cds-header-global-action
      tooltip-alignment="end"
      :tooltip-text="t('settings')"
      @click="settingsOpen = true"
    >
      <cds-icon slot="icon" :icon.prop="Settings20" :size.prop="20" />
    </cds-header-global-action>

    <!-- Outside the header, which always uses the dark theme. -->
    <teleport to="body">
      <about-dialog v-model:open="aboutOpen" />
      <settings-dialog v-model:open="settingsOpen" />
    </teleport>
  </div>
</template>

<i18n lang="yaml">
en:
  about: About this application
  settings: Settings
  toggle_dark_mode_btn: Toggle Dark Mode
ja:
  about: このアプリケーションについて
  settings: 設定
  toggle_dark_mode_btn: ダークモード切り替え
</i18n>

<style lang="scss" scoped>
.actions {
  display: flex;

  // Header icons are neutral; the default ghost button color is for links.
  :deep(cds-icon) {
    color: var(--cds-icon-primary);
  }
}
</style>
