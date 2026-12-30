import { flushPromises, mount } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it } from 'rstack/test';

import { mockIPC } from '@tauri-apps/api/mocks';

import { useGlobalStore } from '@/store';

import MainContent from '../MainContent.vue';

/** Names of the Tauri commands called during a test. */
let calls: string[] = [];

/** Mounts the component on a fresh store. */
const mountContent = () => {
  const pinia = createPinia();
  setActivePinia(pinia);
  return mount(MainContent, { global: { plugins: [pinia] } });
};

beforeEach(() => {
  calls = [];
  mockIPC((command, args) => {
    calls.push(command);
    if (command === 'get_app_version') return '1.2.3';
    if (command === 'echo_message') {
      return `Echo: ${(args as { message: string }).message}`;
    }
    return undefined;
  });
});

describe('MainContent', () => {
  it('shows the version reported by the backend', async () => {
    const wrapper = mountContent();
    await flushPromises();

    expect(wrapper.text()).toContain('Version: 1.2.3');
  });

  it('sends the input to the backend and shows the result', async () => {
    const wrapper = mountContent();
    const [input, output] = wrapper.findAll('cds-textarea');

    // The same path as typing: the element updates `value`, then fires `input`.
    (input!.element as HTMLTextAreaElement).value = 'hello';
    await input!.trigger('input');
    await wrapper.get('cds-button').trigger('click');
    await flushPromises();

    expect((output!.element as HTMLTextAreaElement).value).toBe('Echo: hello');
    expect(useGlobalStore().messageKind).toBe('success');
    expect(useGlobalStore().loading).toBe(false);
  });

  it('shows the reason when the backend fails', async () => {
    const wrapper = mountContent();
    mockIPC(() => {
      throw new Error('broken');
    });
    const input = wrapper.get('cds-textarea');
    (input.element as HTMLTextAreaElement).value = 'hello';
    await input.trigger('input');
    await wrapper.get('cds-button').trigger('click');
    await flushPromises();

    expect(useGlobalStore().messageKind).toBe('error');
    expect(useGlobalStore().message).toMatch(/^Error: .*broken/);
  });

  it('reports an error without calling the backend when the input is empty', async () => {
    const wrapper = mountContent();
    await wrapper.get('cds-button').trigger('click');
    await flushPromises();

    expect(calls).not.toContain('echo_message');
    expect(useGlobalStore().messageKind).toBe('error');
  });
});
