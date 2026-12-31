<script setup lang="ts">
import type Folder16 from '@carbon/icons/es/folder/16.js';

/** Shows a path, with a button to choose another one. */
defineProps<{
  /** Name of the field. */
  label: string;
  /** Chosen path, or an empty string. */
  path: string;
  /** Text of the button. */
  button: string;
  /** Icon of the button. */
  icon: typeof Folder16;
  /** Hint below the path. */
  helper?: string;
}>();

defineEmits<{
  /** The button was pressed. */
  choose: [];
}>();
</script>

<template>
  <div class="path-field">
    <cds-text-input
      readonly
      :label="label"
      :value.prop="path"
      :title="path"
      :helper-text="helper"
    />
    <cds-button kind="tertiary" size="md" @click="$emit('choose')">
      {{ button }}
      <cds-icon slot="icon" :icon.prop="icon" />
    </cds-button>
  </div>
</template>

<style lang="scss" scoped>
@use '@carbon/styles/scss/spacing' as *;

.path-field {
  display: flex;
  gap: $spacing-05;
  align-items: flex-start;
}

cds-text-input {
  flex: 1;
  min-inline-size: 0;
}

cds-button {
  // The same width in every row, for the longest text.
  inline-size: 13rem;

  // Next to the input, below its label (line height and margin).
  margin-block-start: $spacing-06;
}
</style>
