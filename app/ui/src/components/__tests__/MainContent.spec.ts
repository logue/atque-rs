import { flushPromises, mount, type VueWrapper } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it } from 'rstack/test';

import { mockIPC } from '@tauri-apps/api/mocks';

import { useGlobalStore } from '@/store';

import LintPanel from '../LintPanel.vue';
import MainContent from '../MainContent.vue';
import MergePanel from '../MergePanel.vue';
import SplitPanel from '../SplitPanel.vue';

import type { Finding } from '@/composables/useAppCommands';

/** Calls of the split and merge commands during a test. */
let calls: [string, unknown][] = [];
/** Answers of the dialogs, by command. */
let answers: Record<string, string | null> = {};
/** Findings of the lint command. */
let findings: Finding[] = [];
/** Error of the split and merge commands, or an empty string. */
let failure = '';

/** Mounts the component on a fresh store. */
const mountContent = () => {
  const pinia = createPinia();
  setActivePinia(pinia);
  return mount(MainContent, { global: { plugins: [pinia] } });
};

/** Wrapper of a mounted component, which `getComponent` returns without `exists`. */
type Panel = Pick<VueWrapper, 'findAll' | 'get'>;

/** Presses the button with the given text. */
const press = async (panel: Panel, text: string) => {
  const button = panel.findAll('cds-button').find(item => item.text() === text);
  await button!.trigger('click');
  await flushPromises();
};

/** Paths shown in a panel. */
const paths = (panel: Panel) =>
  panel.findAll('cds-text-input').map(input => (input.element as HTMLInputElement).value);

/** Notification shown in a panel. Vue sets its texts as properties. */
const notice = (panel: Panel) =>
  panel.get('cds-inline-notification').element as HTMLElement & { kind: string; subtitle: string };

beforeEach(() => {
  calls = [];
  failure = '';
  findings = [];
  answers = { 'plugin:dialog|open': null, 'plugin:dialog|save': null };
  mockIPC((command, args) => {
    if (command in answers) return answers[command];
    calls.push([command, args]);
    // Tauri rejects with the plain string of the command.
    if (failure) return Promise.reject(failure);
    if (command === 'split_scenario') return { count: 3, warnings: ['a: ignored'] };
    if (command === 'lint_terminals') return findings;
    if (command === 'merge_scenario') return { size: 1234, warnings: [] };
    return undefined;
  });
});

describe('SplitPanel', () => {
  it('suggests a folder next to the scenario, splits and shows the warnings', async () => {
    const panel = mountContent().getComponent(SplitPanel);
    answers['plugin:dialog|open'] = '/maps/My Map.sceA';
    await press(panel, 'Choose file');
    expect(paths(panel)).toEqual(['/maps/My Map.sceA', '/maps/My Map']);

    await press(panel, 'Split');
    expect(calls).toEqual([
      [
        'split_scenario',
        { scenario: '/maps/My Map.sceA', folder: '/maps/My Map', encoding: null, locale: 'en' }
      ]
    ]);
    expect(notice(panel).title).toBe('Wrote 3 files');
    expect(panel.text()).toContain('1 warning');
    expect(panel.text()).toContain('a: ignored');
    expect(useGlobalStore().loading).toBe(false);
  });

  it.each([
    ['C:\\maps.old\\Map', 'C:\\maps.old\\Map Files'],
    ['C:\\maps.old\\Map.sceA', 'C:\\maps.old\\Map']
  ])('suggests another path than %s', async (scenario, folder) => {
    const panel = mountContent().getComponent(SplitPanel);
    answers['plugin:dialog|open'] = scenario;
    await press(panel, 'Choose file');
    expect(paths(panel)).toEqual([scenario, folder]);
  });

  it('shows the reason of a failure', async () => {
    const panel = mountContent().getComponent(SplitPanel);
    answers['plugin:dialog|open'] = '/maps/Map.sceA';
    await press(panel, 'Choose file');
    failure = '/maps/Map: the folder is not empty';
    await press(panel, 'Split');

    expect(notice(panel).kind).toBe('error');
    expect(notice(panel).subtitle).toBe(failure);
    expect(useGlobalStore().loading).toBe(false);
  });
});

describe('MergePanel', () => {
  it('gives the options their value before the lists first render', () => {
    const items = mountContent().getComponent(MergePanel).findAll('cds-select-item');
    // Without `await`: later is too late for cds-select to select the default.
    expect(items.map(item => item.element.getAttribute('value'))).toEqual([
      'auto',
      'shift-jis',
      'mac-roman',
      'auto',
      'legacy',
      'embed'
    ]);
  });

  it('merges with the selected options', async () => {
    const panel = mountContent().getComponent(MergePanel);
    answers['plugin:dialog|open'] = '/maps/Map';
    await press(panel, 'Choose folder');
    answers['plugin:dialog|save'] = '/maps/New.sceA';
    await press(panel, 'Choose destination');
    const [encoding, pictures] = panel.findAll('cds-select');
    await encoding!.trigger('cds-select-selected', { detail: { value: 'mac-roman' } });
    await pictures!.trigger('cds-select-selected', { detail: { value: 'embed' } });
    await press(panel, 'Merge');

    expect(calls).toEqual([
      [
        'merge_scenario',
        {
          folder: '/maps/Map',
          scenario: '/maps/New.sceA',
          encoding: 'mac-roman',
          pictures: 'embed',
          locale: 'en'
        }
      ]
    ]);
    expect(notice(panel).title).toBe('Wrote 1,234 bytes');
  });

  it('forgets the destination when another folder is chosen, but not on cancel', async () => {
    const panel = mountContent().getComponent(MergePanel);
    answers['plugin:dialog|open'] = '/maps/A';
    await press(panel, 'Choose folder');
    answers['plugin:dialog|save'] = '/maps/A2.sceA';
    await press(panel, 'Choose destination');

    answers['plugin:dialog|open'] = null;
    await press(panel, 'Choose folder');
    expect(paths(panel)).toEqual(['/maps/A', '/maps/A2.sceA']);

    answers['plugin:dialog|open'] = '/maps/B';
    await press(panel, 'Choose folder');
    expect(paths(panel)).toEqual(['/maps/B', '']);
  });
});

describe('LintPanel', () => {
  it('groups the findings by file', async () => {
    const panel = mountContent().getComponent(LintPanel);
    answers['plugin:dialog|open'] = '/maps/Map';
    await press(panel, 'Choose folder');
    await press(panel, 'Check');
    expect(notice(panel).title).toBe('No problems found');
    expect(notice(panel).kind).toBe('success');

    const finding = { column: 1, severity: 'warning', message: 'm' } as const;
    findings = [
      { ...finding, path: 'a', line: 3 },
      { ...finding, path: 'a', line: 7, severity: 'error' },
      { ...finding, path: 'b', line: 2 }
    ];
    await press(panel, 'Check');
    expect(calls.at(-1)).toEqual(['lint_terminals', { folder: '/maps/Map', locale: 'en' }]);
    expect(notice(panel).title).toBe('Found 3 problems');
    expect(notice(panel).kind).toBe('warning');
    expect(panel.findAll('section').map(section => section.findAll('tr').length)).toEqual([2, 1]);
    expect(panel.findAll('tr')[1]!.text()).toContain('7:1');
  });
});
