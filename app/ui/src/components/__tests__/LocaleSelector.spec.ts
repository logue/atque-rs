import { mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { describe, expect, it } from 'rstack/test';

import { i18n } from '@/plugins/i18n';
import { useConfigStore } from '@/store';

import LocaleSelector from '../LocaleSelector.vue';

describe('LocaleSelector', () => {
  it('switches the locale and checks the selected item', async () => {
    const pinia = createPinia();
    setActivePinia(pinia);
    const store = useConfigStore();
    store.setLocale('en');
    const wrapper = mount(LocaleSelector, {
      global: { plugins: [pinia, i18n] }
    });

    /** Checked state of each menu item. */
    const checked = () =>
      wrapper.findAll('cds-menu-item').map(item => item.attributes('aria-checked'));
    expect(checked()).toEqual(['true', 'false']);

    await wrapper.findAll('cds-menu-item')[1]!.trigger('click');

    expect(store.locale).toBe('ja');
    expect(checked()).toEqual(['false', 'true']);
  });
});
