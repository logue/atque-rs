import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'rstack/test';

import AboutDialog from '../modals/AboutDialog.vue';

describe('AboutDialog', () => {
  it('fills the version and the build date into the translated sentences', () => {
    const wrapper = mount(AboutDialog, { props: { open: true } });
    const values = wrapper.findAll('var').map(value => value.text());

    expect(values).toHaveLength(2);
    expect(wrapper.text()).toContain(`Version ${values[0]}`);
    expect(wrapper.text()).toContain(`Build: ${values[1]}`);
  });
});
