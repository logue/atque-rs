<script setup lang="ts">
import { extensionFilters, useFileSystem } from '@/composables/useFileSystem';

import type Folder16 from '@carbon/icons/es/folder/16.js';

/** Shows a path, with a button that opens a dialog to choose another one. */
const props = defineProps<{
  /** Name of the field. */
  label: string;
  /** Chosen path, or an empty string. */
  path: string;
  /** Text of the button. */
  button: string;
  /** Icon of the button. */
  icon: typeof Folder16;
  /** What to choose: a file to read, a file to write, or a folder. */
  mode: 'open' | 'save' | 'folder';
  /** Extensions of the files to choose from, without a dot. All files without any. */
  extensions?: readonly string[];
  /** Path that the dialog for a file to write starts with. */
  suggestion?: string;
  /** Hint below the path. */
  helper?: string;
}>();

const emit = defineEmits<{
  /** A path was chosen. Not sent when the dialog is canceled. */
  choose: [path: string];
}>();

const { selectFiles, selectFolder, saveFile } = useFileSystem();

/** Opens the dialog. */
const choose = async () => {
  const filters = extensionFilters(props.extensions);
  const path =
    props.mode === 'folder'
      ? await selectFolder()
      : props.mode === 'save'
        ? await saveFile({ defaultPath: props.suggestion, filters })
        : await selectFiles({ filters });
  if (typeof path === 'string') emit('choose', path);
};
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
    <cds-button kind="tertiary" size="md" @click="choose">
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
