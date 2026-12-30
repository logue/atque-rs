import { defineStore } from 'pinia';
import { type Ref, ref } from 'vue';

/** Carbon notification kind. */
export type MessageKind = 'info' | 'success' | 'warning' | 'error';

/** Global Store */
const useGlobalStore = defineStore('global', () => {
  // State

  /** Loading overlay */
  const loading: Ref<boolean> = ref(false);
  /** ProgressBar Percentage */
  const progress: Ref<number | null> = ref(null);
  /** Toast text */
  const message: Ref<string> = ref('');
  /** Toast kind */
  const messageKind: Ref<MessageKind> = ref('info');
  // Actions

  /**
   * Show loading Overlay
   *
   * @param display - visibility
   */
  function setLoading(display: boolean): void {
    loading.value = display;
    if (!display) {
      // Reset Progress value
      progress.value = null;
    }
  }

  /**
   * Update progress value
   *
   * @param v - progress value
   */
  function setProgress(v: number | null = null): void {
    // update progress value
    progress.value = v;
    // display loading overlay
    loading.value = v !== null;
  }

  /**
   * Show toast message. Call without arguments to clear it.
   *
   * @param msg - toast message
   * @param kind - toast kind
   */
  function setMessage(msg = '', kind: MessageKind = 'info'): void {
    message.value = msg;
    messageKind.value = kind;
  }

  return {
    loading,
    progress,
    message,
    messageKind,
    setLoading,
    setProgress,
    setMessage
  };
});

export { useGlobalStore };
