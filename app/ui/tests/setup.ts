import { config } from '@vue/test-utils';
import { afterEach } from 'rstack/test';

import { clearMocks } from '@tauri-apps/api/mocks';

import '@/plugins/carbon';
import { i18n } from '@/plugins/i18n';

i18n.global.locale.value = 'en';
config.global.plugins = [i18n];

afterEach(() => {
  clearMocks();
  localStorage.clear();
});
