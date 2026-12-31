<script setup lang="ts">
import { computed } from 'vue';

import AppBarMenuComponent from '@/components/AppBarMenuComponent.vue';
import MainContent from '@/components/MainContent.vue';
import { useConfigStore, useGlobalStore, useTerminalColorStore } from '@/store';

/** Global Store */
const globalStore = useGlobalStore();

// Applies the saved theme and locale to the document.
useConfigStore();
void useTerminalColorStore().load();

/** Title - Get from rstack.config.ts define */
const title = __APP_NAME__;

/** Toast visibility */
const hasMessage = computed(() => globalStore.message !== '');
</script>

<template>
  <!-- The header stays dark in both themes. -->
  <cds-header class="cds--g100" :aria-label="title">
    <h1 class="app-title">{{ title }}</h1>
    <app-bar-menu-component class="app-actions" />
    <cds-progress-bar
      v-if="globalStore.loading"
      class="app-progress"
      :value.prop="globalStore.progress ?? undefined"
      hide-label
      size="small"
      :label="title"
    />
  </cds-header>

  <main class="app-main">
    <main-content />
  </main>

  <cds-loading v-if="globalStore.loading" active overlay />

  <cds-toast-notification
    v-if="hasMessage"
    class="app-toast"
    open
    :kind="globalStore.messageKind"
    :subtitle="globalStore.message"
    :timeout.prop="5000"
    @cds-notification-closed="globalStore.setMessage()"
  />
</template>

<style lang="scss">
@use '@carbon/styles/scss/spacing' as *;
@use '@carbon/styles/scss/type';

.app-title {
  @include type.type-style('heading-compact-01');

  padding-inline: $spacing-05;
  color: var(--cds-text-primary);
}

.app-actions {
  margin-inline-start: auto;
}

.app-progress {
  position: absolute;
  inset: auto 0 0;
}

.app-main {
  // 3rem is the fixed height of cds-header.
  padding: calc(3rem + #{$spacing-06}) $spacing-06 $spacing-06;
}

.app-toast {
  position: fixed;
  inset: auto $spacing-05 $spacing-05 auto;
  z-index: 9000;
}
</style>
