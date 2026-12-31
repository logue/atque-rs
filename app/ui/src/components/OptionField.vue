<script setup lang="ts" generic="T extends string">
/** Drop-down list for one of a few options. */
defineProps<{
  /** Name of the field. */
  label: string;
  /** Hint below the list. */
  helper?: string;
  /** Values and their texts, in order. */
  options: { value: T; text: string }[];
  /** Whether the selection cannot be changed. */
  disabled?: boolean;
}>();

/** Selected value */
const model = defineModel<T>({ required: true });
</script>

<template>
  <!-- `.attr`: cds-select reads the attributes of its items when it first renders,
       and a property would only become an attribute after that. -->
  <cds-select
    :value.prop="model"
    :label-text="label"
    :helper-text="helper"
    :disabled.prop="disabled"
    @cds-select-selected="model = $event.detail.value"
  >
    <cds-select-item v-for="{ value, text } in options" :key="value" :value.attr="value">
      {{ text }}
    </cds-select-item>
  </cds-select>
</template>
