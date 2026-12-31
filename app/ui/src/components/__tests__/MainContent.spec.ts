import { flushPromises, mount, type VueWrapper } from '@vue/test-utils';
import { createPinia, setActivePinia } from 'pinia';
import { beforeEach, describe, expect, it } from 'rstack/test';

import { mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import CodeMirror from 'vue-codemirror6';

import { useGlobalStore, useTerminalColorStore } from '@/store';

import EditPanel from '../EditPanel.vue';
import LintPanel from '../LintPanel.vue';
import MainContent from '../MainContent.vue';
import MergePanel from '../MergePanel.vue';
import SplitPanel from '../SplitPanel.vue';

import type { Finding, Notice, Preview } from '@/composables/useAppCommands';

/** Calls of the split and merge commands during a test. */
let calls: [string, unknown][] = [];
/** Answers of the dialogs, by command. */
let answers: Record<string, string | null> = {};
/** Warnings of the split command. */
const warnings: Notice[] = [
  { level: 1, levelName: 'First', file: 'First.term.txt', message: 'kept' },
  { level: null, levelName: null, file: 'Resources/PICT/1.pct', message: 'kept, too' },
  { level: 2, levelName: 'Second', file: null, message: 'lost' }
];
/** Findings of the lint command. */
let findings: Finding[] = [];
/** Answer of the preview command. */
let preview: Preview = { findings: [], groups: [] };
/** Error of the split and merge commands, or an empty string. */
let failure = '';
/** Options of the last file dialog. */
let dialog: { directory?: boolean; defaultPath?: string; filters?: unknown } = {};

/** Levels of the opened scenario. */
const levels = [
  { index: 0, name: 'Empty', hasTerminals: false },
  { index: 1, name: 'First', hasTerminals: true }
];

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
  preview = { findings: [], groups: [] };
  answers = { 'plugin:dialog|open': null, 'plugin:dialog|save': null };
  mockWindows('main');
  mockIPC((command, args) => {
    if (command.startsWith('plugin:event|')) return 1;
    if (/^plugin:dialog\|(open|save)$/.test(command)) {
      ({ options: dialog } = args as { options: typeof dialog });
    }
    if (command in answers) return answers[command];
    calls.push([command, args]);
    // Tauri rejects with the plain string of the command.
    if (failure) return Promise.reject(failure);
    if (command === 'split_scenario') return { count: 3, warnings };
    if (command === 'load_terminal_colors') {
      const marathon = ['#0f0', '#fff'];
      return { scheme: 'marathon', custom: [], marathon, rubicon: [], error: null };
    }
    if (command === 'open_terminals') {
      return { encoding: 'shift-jis', warning: null, levels };
    }
    if (command === 'read_terminals') return { text: 'one\ntwo', incomplete: [] };
    if (command === 'preview_terminals') return preview;
    if (command === 'terminal_picture') return null;
    if (command === 'save_terminals') return 99;
    if (command === 'lint_terminals') return findings;
    if (command === 'merge_scenario') return { size: 1234, warnings: [] };
    return undefined;
  });
});

describe('File dialogs', () => {
  const both = [{ name: '*.sceA, *.imgA', extensions: ['sceA', 'imgA'] }];
  const scenarios = [{ name: '*.sceA', extensions: ['sceA'] }];

  it('limit the files to split, merge and edit by their extension', async () => {
    const content = mountContent();
    await press(content.getComponent(SplitPanel), 'Choose file');
    expect(dialog.filters).toEqual(both);

    const merge = content.getComponent(MergePanel);
    answers['plugin:dialog|open'] = '/maps/A';
    await press(merge, 'Choose folder');
    expect(dialog.directory).toBe(true);
    expect(dialog.filters).toBeUndefined();
    await press(merge, 'Choose destination');
    expect(dialog).toMatchObject({ defaultPath: '/maps/A merged.sceA', filters: both });

    const edit = content.getComponent(EditPanel);
    answers['plugin:dialog|open'] = '/maps/A.sceA';
    await press(edit, 'Choose file');
    expect(dialog.filters).toEqual(scenarios);
    await press(edit, 'Save as');
    expect(dialog).toMatchObject({ defaultPath: '/maps/A edited.sceA', filters: scenarios });

    // Stops the delayed preview, which would run during another test.
    content.unmount();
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
    expect(panel.text()).toContain('3 warnings');
    const rows = panel.findAll('cds-structured-list-row');
    expect(
      rows.map(row => row.findAll('cds-structured-list-cell').map(cell => cell.text()))
    ).toEqual([
      ['1', 'First', 'First.term.txt', 'kept'],
      ['–', '–', 'Resources/PICT/1.pct', 'kept, too'],
      ['2', 'Second', '–', 'lost']
    ]);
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

describe('EditPanel', () => {
  /** Waits for the delay of the preview. */
  const settle = async () => {
    await new Promise(resolve => setTimeout(resolve, 300));
    await flushPromises();
  };

  /** Mounts the panel and opens a scenario. */
  const openScenario = async () => {
    const panel = mountContent().getComponent(EditPanel);
    answers['plugin:dialog|open'] = '/maps/My Map.sceA';
    await press(panel, 'Choose file');
    await settle();
    return panel;
  };

  /** Editor of the panel. */
  const viewOf = (panel: Panel) => (panel as VueWrapper).getComponent(CodeMirror).vm.view!;

  /** Replaces the text in the editor. */
  const type = async (panel: Panel, insert: string) => {
    const view = viewOf(panel);
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert } });
    await flushPromises();
  };

  /** Arguments of the calls of a command. */
  const callsOf = (name: string) =>
    calls.filter(([command]) => command === name).map(call => call[1]);

  it('opens the first level with terminals', async () => {
    const panel = await openScenario();
    expect(callsOf('open_terminals')).toEqual([
      { scenario: '/maps/My Map.sceA', encoding: null, locale: 'en' }
    ]);
    expect(callsOf('read_terminals')).toEqual([{ level: 1, locale: 'en' }]);
    expect(viewOf(panel).state.doc.toString()).toBe('one\ntwo');
    expect(panel.text()).toContain('0 Empty (no terminals)');
  });

  it('asks for another file first, then saves to it again', async () => {
    const panel = await openScenario();
    answers['plugin:dialog|save'] = '/maps/New.sceA';
    await type(panel, 'three');
    expect(panel.text()).toContain('* 1 First');
    await press(panel, 'Save');
    const edits = [{ level: 1, text: 'three' }];
    expect(callsOf('save_terminals')).toEqual([
      { scenario: '/maps/New.sceA', edits, locale: 'en' }
    ]);
    expect(notice(panel).title).toBe('Wrote 99 bytes');
    expect(panel.text()).not.toContain('* 1 First');
    expect(paths(panel)).toEqual(['/maps/New.sceA']);

    // No dialog, and also the text that went back to the original.
    answers['plugin:dialog|save'] = null;
    await type(panel, 'one\ntwo');
    await press(panel, 'Save');
    expect(callsOf('save_terminals')[1]).toEqual({
      scenario: '/maps/New.sceA',
      edits: [{ level: 1, text: 'one\ntwo' }],
      locale: 'en'
    });
  });

  it('keeps the changes after a failure and a canceled question', async () => {
    const panel = await openScenario();
    answers['plugin:dialog|save'] = '/maps/New.sceA';
    await type(panel, 'three');
    failure = '1 First: wrong';
    await press(panel, 'Save');
    expect(notice(panel).subtitle).toBe(failure);
    expect(panel.text()).toContain('* 1 First');

    failure = '';
    answers['plugin:dialog|message'] = 'Cancel';
    answers['plugin:dialog|open'] = '/maps/Other.sceA';
    await press(panel, 'Choose file');
    expect(callsOf('open_terminals')).toHaveLength(1);
    expect(viewOf(panel).state.doc.toString()).toBe('three');
  });

  it('shows wide pictures at full size, with or without the frame', async () => {
    const picture = { url: 'data:,', width: 614, height: 266, cinemascope: false };
    answers['terminal_picture'] = picture as never;
    const group = { terminal: 0, line: 1, kind: 'PICT', argument: 201, lines: [] };
    preview = { findings: [], groups: [{ ...group, placement: 'left' }] };
    const position = (panel: Panel) => {
      const image = panel.get('image');
      return ['x', 'y', 'width', 'height'].map(name => Number(image.attributes(name)));
    };
    const lost = await openScenario();
    expect(position(lost)).toEqual([9, 27, 614, 266]);
    expect(lost.text()).toContain('Saving adds the frame');

    picture.cinemascope = true;
    const intact = await openScenario();
    expect(position(intact)).toEqual([9, 27, 614, 266]);
    expect(intact.text()).not.toContain('Cinemascope');
  });

  it('shows the group of the cursor, and goes to a problem', async () => {
    const run = { bold: false, italic: false, underline: false, color: 0 };
    const group = { terminal: 0, placement: 'left', argument: null } as const;
    preview = {
      findings: [{ path: '', line: 2, column: 3, severity: 'warning', message: 'm' }],
      groups: [
        { ...group, line: 1, kind: 'INFORMATION', lines: [[{ ...run, text: 'aあb' }]] },
        { ...group, line: 2, kind: 'PICT', argument: 604, lines: [[{ ...run, text: 'next' }]] }
      ]
    };
    const panel = await openScenario();
    await useTerminalColorStore().load();
    expect(panel.get('svg').text()).toBe('aあb');
    // Half-width characters have 8 pixels, full-width ones 12.
    expect(panel.get('.run').attributes('x')).toBe('72 80 92');
    expect(panel.get('.run').attributes('fill')).toBe('#0f0');

    await panel.get('.findings button').trigger('click');
    await flushPromises();
    expect(viewOf(panel).state.selection.main.head).toBe(6);
    expect(panel.findAll('.cm-lint-marker-warning')).toHaveLength(1);
    expect(callsOf('terminal_picture')).toEqual([{ id: 604, locale: 'en' }]);
    expect(panel.get('svg').text()).toContain('No picture 604 in this scenario');
    expect(panel.get('.run').attributes('x')).toBe('324 332 340 348');
  });
});
