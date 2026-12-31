import { defineStore } from 'pinia';
import { computed, ref } from 'vue';

import { type ColorScheme, useAppCommands } from '@/composables/useAppCommands';

/** Text colors of terminals (saved in the settings file of the backend) */
const useTerminalColorStore = defineStore('terminalColors', () => {
  const { loadTerminalColors, saveTerminalColors, importTerminalColors } = useAppCommands();

  /** Set of colors in use */
  const scheme = ref<ColorScheme>('marathon');
  /** Colors of the user as `#rrggbb`, which stay when another set is in use */
  const custom = ref<string[]>([]);
  /** Colors that cannot be changed */
  const presets = ref<{ marathon: string[]; rubicon: string[] }>({ marathon: [], rubicon: [] });
  /** Why the settings file cannot be read or written, or an empty string */
  const error = ref('');

  /** Colors of `$C0` to `$C7` as `#rrggbb` */
  const colors = computed(() =>
    scheme.value === 'custom' ? custom.value : presets.value[scheme.value]
  );

  /** Loads the settings. */
  const load = async () => {
    try {
      const loaded = await loadTerminalColors();
      presets.value = { marathon: loaded.marathon, rubicon: loaded.rubicon };
      custom.value = loaded.custom;
      scheme.value = loaded.scheme;
      error.value = loaded.error ?? '';
    } catch (reason) {
      error.value = String(reason);
    }
  };

  /** The last write, so that a later one does not finish before it */
  let writing = Promise.resolve();

  /**
   * Saves the current settings.
   *
   * @returns A promise that resolves when they are written.
   */
  const save = () => {
    const settings = { scheme: scheme.value, custom: [...custom.value] };
    writing = writing.then(async () => {
      try {
        await saveTerminalColors(settings);
        error.value = '';
      } catch (reason) {
        error.value = String(reason);
      }
    });
    return writing;
  };

  /**
   * Selects a set of colors.
   *
   * @param value Name of the set.
   * @returns A promise that resolves when it is saved.
   */
  const setScheme = (value: ColorScheme) => {
    scheme.value = value;
    return save();
  };

  /**
   * Changes a color of the user.
   *
   * @param index Number of the color in `$C`.
   * @param color New color as `#rrggbb`.
   * @returns A promise that resolves when it is saved.
   */
  const setColor = (index: number, color: string) => {
    custom.value = custom.value.map((old, number) => (number === index ? color : old));
    return save();
  };

  /**
   * Replaces the colors in use by those that an MML file sets, and uses the
   * result as the colors of the user.
   *
   * @param path Path of the MML file.
   * @returns Whether the file sets any text color. If not, nothing changes.
   * @throws The message of the backend if the file cannot be read, as a string.
   */
  const importMml = async (path: string) => {
    const imported = await importTerminalColors(path, colors.value);
    if (!imported) return false;
    custom.value = imported;
    await setScheme('custom');
    return true;
  };

  return { scheme, custom, colors, error, load, setScheme, setColor, importMml };
});

export { useTerminalColorStore };
