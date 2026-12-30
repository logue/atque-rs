import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it } from 'rstack/test';
import { nextTick } from 'vue';

import { i18n } from '@/plugins/i18n';

import { useConfigStore } from '../ConfigStore';

beforeEach(() => {
  setActivePinia(createPinia());
});

describe('ConfigStore', () => {
  it('switches the Carbon theme class on the root element', async () => {
    const store = useConfigStore();
    store.theme = false;
    await nextTick();
    expect(document.documentElement.classList.contains('cds--white')).toBe(true);

    store.toggleTheme();
    await nextTick();
    expect(document.documentElement.classList.contains('cds--g100')).toBe(true);
    expect(document.documentElement.classList.contains('cds--white')).toBe(false);
  });

  it('applies the locale to vue-i18n and the document', async () => {
    useConfigStore().setLocale('ja');
    await nextTick();

    expect(i18n.global.locale.value).toBe('ja');
    expect(document.documentElement.lang).toBe('ja');
  });

  it('falls back to English for a locale that is not supported', async () => {
    const store = useConfigStore();
    store.setLocale('zhHant');
    await nextTick();

    expect(store.locale).toBe('en');
    expect(i18n.global.locale.value).toBe('en');
    expect(document.documentElement.lang).toBe('en');
  });
});
