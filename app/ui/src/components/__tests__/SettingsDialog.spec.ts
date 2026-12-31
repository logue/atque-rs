import { flushPromises, mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it } from 'rstack/test';

import { mockIPC } from '@tauri-apps/api/mocks';

import { useTerminalColorStore } from '@/store';

import SettingsDialog from '../modals/SettingsDialog.vue';

/** Makes a set of eight equal colors. */
const colors = (color: string) => Array.from({ length: 8 }, () => color);

/** Settings that were saved during a test. */
let saved: unknown[] = [];
/** Colors in the chosen MML file, or null. */
let imported: string[] | null = null;
/** Arguments of the last import. */
let importArgs: unknown;
/** Error of the settings file, or null. */
let error: string | null = null;

/** Mounts the open dialog with loaded settings. */
const mountDialog = async () => {
  const pinia = createPinia();
  setActivePinia(pinia);
  const dialog = mount(SettingsDialog, {
    props: { open: true },
    global: { plugins: [pinia] }
  });
  await useTerminalColorStore().load();
  await flushPromises();
  return dialog;
};

beforeEach(() => {
  saved = [];
  imported = null;
  importArgs = undefined;
  error = null;
  mockIPC((command, args) => {
    if (command === 'plugin:dialog|open') return '/Scripts/Terminals.mml';
    if (command === 'load_terminal_colors') {
      return {
        scheme: 'marathon',
        custom: colors('#111111'),
        marathon: colors('#222222'),
        rubicon: colors('#333333'),
        error
      };
    }
    if (command === 'save_terminal_colors') {
      saved.push((args as { colors: unknown }).colors);
      return undefined;
    }
    if (command === 'import_terminal_colors') {
      importArgs = args;
      return imported;
    }
    return undefined;
  });
});

describe('SettingsDialog', () => {
  it('starts with the colors of Marathon and saves another set', async () => {
    const dialog = await mountDialog();
    const store = useTerminalColorStore();
    expect(store.colors).toEqual(colors('#222222'));
    expect(dialog.findAll('input')).toHaveLength(8);
    expect(dialog.get('input').attributes()).toHaveProperty('disabled');

    await dialog.get('cds-select').trigger('cds-select-selected', { detail: { value: 'rubicon' } });
    await flushPromises();
    expect(store.colors).toEqual(colors('#333333'));
    expect(saved).toEqual([{ scheme: 'rubicon', custom: colors('#111111') }]);
  });

  it('changes a single custom color', async () => {
    const dialog = await mountDialog();
    await useTerminalColorStore().setScheme('custom');
    await flushPromises();
    const input = dialog.findAll('input')[4]!;
    (input.element as HTMLInputElement).value = '#abcdef';
    await input.trigger('change');
    await flushPromises();
    const expected = colors('#111111');
    expected[4] = '#abcdef';
    expect(saved.at(-1)).toEqual({ scheme: 'custom', custom: expected });
  });

  it('replaces the current colors with those of an MML file', async () => {
    const dialog = await mountDialog();
    imported = colors('#444444');
    await dialog.get('cds-button').trigger('click');
    await flushPromises();
    expect(importArgs).toEqual({
      path: '/Scripts/Terminals.mml',
      colors: colors('#222222'),
      locale: 'en'
    });
    expect(saved).toEqual([{ scheme: 'custom', custom: imported }]);
    expect(useTerminalColorStore().colors).toEqual(imported);
  });

  it('keeps the colors if the MML file has none', async () => {
    const dialog = await mountDialog();
    await dialog.get('cds-button').trigger('click');
    await flushPromises();
    expect(saved).toEqual([]);
    const notice = dialog.get('cds-inline-notification').element as HTMLElement & {
      kind: string;
    };
    expect(notice.kind).toBe('warning');
  });

  it('shows a problem with the settings file until they are saved', async () => {
    error = 'settings.toml: wrong';
    const dialog = await mountDialog();
    expect(dialog.findAll('cds-inline-notification')).toHaveLength(1);
    await useTerminalColorStore().setScheme('rubicon');
    await flushPromises();
    expect(dialog.findAll('cds-inline-notification')).toHaveLength(0);
  });
});
