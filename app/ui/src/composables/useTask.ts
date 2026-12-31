import { ref, shallowRef } from 'vue';

import { useGlobalStore } from '@/store';

/**
 * Runs a backend task and keeps its outcome for the screen.
 *
 * @returns The report or the error of the last run, and functions to run and reset.
 */
export function useTask<T>() {
  const globalStore = useGlobalStore();

  /** Report of the last run, if it succeeded. */
  const report = shallowRef<T | null>(null);
  /** Message of the last run, if it failed. */
  const error = ref('');

  /** Forgets the last run. */
  const reset = () => {
    report.value = null;
    error.value = '';
  };

  /**
   * Runs a task behind the loading overlay.
   *
   * @param task Function that does the work.
   * @returns A promise resolved when the task has ended, even if it failed.
   */
  const run = async (task: () => Promise<T>) => {
    reset();
    globalStore.setLoading(true);
    try {
      report.value = await task();
    } catch (reason) {
      error.value = reason instanceof Error ? reason.message : String(reason);
    } finally {
      globalStore.setLoading(false);
    }
  };

  return { report, error, reset, run };
}
