---
description: 'Use when writing Vue 3 components, composables, stores, or TypeScript code in the frontend. Covers Carbon Web Components, Pinia state management, vue-i18n, Tauri API calls, and project-specific conventions.'
applyTo: 'app/ui/src/**'
---

# Frontend Conventions

## Component Patterns (Vue 3 + Carbon)

- Use **Composition API with `<script setup lang="ts">`** — no Options API.
- Carbon custom elements (`cds-*`) are registered in `app/ui/src/plugins/carbon.ts`; add new ones there.
- Import icons from `@carbon/icons/es/<name>/<size>.js` and render them with `<cds-icon>`.
- Pass booleans, numbers and objects with `.prop`.

```vue
<script setup lang="ts">
import { ref } from 'vue';
import { useI18n } from 'vue-i18n';

import Add16 from '@carbon/icons/es/add/16.js';

const { t } = useI18n();
</script>

<template>
  <cds-button :disabled.prop="false">
    {{ t('section.add') }}
    <cds-icon slot="icon" :icon.prop="Add16" />
  </cds-button>
</template>
```

## i18n — Both Locales Required

Every UI string must exist for **both locales** (`en`, `ja`), in the component's `<i18n>` block or `app/ui/src/locales/*.yaml`. Never hard-code display text.

```typescript
// In component
const { t } = useI18n();
t('mySection.myKey');
```

Never assemble a sentence from several keys or by concatenation. Use one key with placeholders, plural forms, or `<i18n-t>` for markup inside the sentence (see "One Sentence, One Key" in `TRANSLATION.md`):

```typescript
t('apples', { count }, count); // en: 'There is one apple. | There are {count} apples.'
```

Add the keys for both locales before committing.

## Tauri API Calls

```typescript
import { invoke } from '@tauri-apps/api/core';

// Always type the return value
const result = await invoke<string>('command_name', { param: 'value' });
```

Listen for backend events via `useLogger` composable (already set up in `app/ui/src/composables/useLogger.ts`). Avoid calling `listen()` directly in components.

## State Management (Pinia)

| Store         | Location                          | Usage                                         |
| ------------- | --------------------------------- | --------------------------------------------- |
| `ConfigStore` | `app/ui/src/store/ConfigStore.ts` | Theme, locale — **persisted** to localStorage |
| `GlobalStore` | `app/ui/src/store/GlobalStore.ts` | Loading, progress, toast messages — transient |

```typescript
import { useGlobalStore } from '@/store';
const globalStore = useGlobalStore();
globalStore.setLoading(true);
globalStore.setMessage('Done', 'success'); // info | success | warning | error
```

## Composables

Add new composables to `app/ui/src/composables/` following the `use*` naming convention. Each composable should isolate a single concern.

Existing composables:

- `useAppCommands.ts` — typed wrappers around the Tauri commands
- `useFileSystem.ts` — open/save dialogs via Tauri fs plugin
- `useLogger.ts` — subscribes to backend log events
- `useNotification.ts` — system notifications
- `useTask.ts` — runs a split or merge, and keeps its report or error

## Notifications

```typescript
import { useNotification } from '@/composables/useNotification';
// The titles live in the global locale files.
const { t } = useI18n({ useScope: 'global' });
const notification = useNotification(t);
notification.success(t('message.done'));
notification.error(t('message.failed'));
```

## pnpm Scoping

Run frontend-only commands with `pnpm --filter atque-ui <cmd>`. Never run `pnpm` at repo root for frontend-specific tasks.

## Path Aliases

Use `@/` for `app/ui/src/` in all imports:

```typescript
import MyComponent from '@/components/MyComponent.vue';
import { useGlobalStore } from '@/store';
```
