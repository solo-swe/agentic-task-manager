import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { fireEvent, render, waitFor, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { MenuDef } from '../../src/lib/api/menu';
import KeysDialog from '../../src/lib/dialogs/KeysDialog.svelte';
import { pageKeys } from '../../src/lib/reviews/keys';
import { keymapOf, type Keymap } from '../../src/lib/shortcuts';

const MENUS: MenuDef[] = [
  {
    label: 'File',
    windows: false,
    entries: [
      { type: 'item', action: { kind: 'close_tab' }, label: 'Close Tab', accelerator: 'CmdOrCtrl+W', checked: null },
    ],
  },
];

const rowsOf = (id: string) =>
  [...document.querySelectorAll(`#${id} tr`)].map((r) =>
    [...r.querySelectorAll('td')].map((td) => td.textContent?.replace(/\u00a0/g, ' ').trim()),
  );
const MAC = keymapOf([], true);
const OTHERS = keymapOf([], false);
const show = (
  props: Partial<{ open: boolean; inApp: boolean; keymap: Keymap; pageRows: ReturnType<typeof pageKeys> }>,
) => {
  const onclose = vi.fn();
  const view = render(KeysDialog, {
    open: true,
    keymap: MAC,
    inApp: true,
    pageRows: [],
    pageName: 'On a code review',
    onclose,
    ...props,
  });
  return { ...view, onclose };
};

describe('the list of keys (ATM-1322, docs/keyboard-shortcuts-design.md §3.6)', () => {
  afterEach(() => clearMocks());

  it('in the app: its keys, the menus’ asked of the app as they are now, in one part; no page part on a page without keys', async () => {
    mockIPC((command) => (command === 'menu' ? MENUS : null));
    show({});
    await waitFor(() => expect(rowsOf('keys-app')).toContainEqual(['⌘W', 'Close Tab']));
    expect(rowsOf('keys-app')[0]).toEqual(['⌘1 to ⌘8 ⌘9', 'The sidebar’s entries in order; the last one']);
    expect(rowsOf('keys-app').at(-1)).toEqual(['?', 'This list']);
    expect(document.querySelector('#keys-page')).toBeNull();
    expect(document.querySelector('#keys-panel h4')).toHaveTextContent('In the app');
  });

  it('on a code review: its keys after the app’s, under their own heading', async () => {
    mockIPC(() => MENUS);
    show({ pageRows: pageKeys(OTHERS), keymap: OTHERS });
    await waitFor(() => expect(rowsOf('keys-app')).toContainEqual(['Ctrl+W Ctrl+F4', 'Close Tab']));
    expect(rowsOf('keys-page')).toHaveLength(pageKeys(OTHERS).length);
    expect(rowsOf('keys-page')[0]).toEqual(['n p', 'The next and previous change']);
    expect([...document.querySelectorAll('#keys-panel h4')].map((h) => h.textContent)).toEqual([
      'In the app',
      'On a code review',
    ]);
  });

  it('in a browser: no menus asked for, the page’s keys only', () => {
    const asked = vi.fn();
    mockIPC(asked);
    show({ inApp: false });
    expect(asked).not.toHaveBeenCalled();
    expect(rowsOf('keys-app').map((r) => r[0])).toEqual(['⌥⌘1 to ⌥⌘9', 'Hold ⌥⌘', 'q', '?']);
    expect(document.querySelector('#keys-panel h4')).toHaveTextContent('On every page');
  });

  it('the keys in force: a changed key shows as set, one taken away is left out', () => {
    mockIPC(vi.fn());
    const keymap = keymapOf(
      [
        { action: 'add_to_inbox', platform: 'mac', key: 'I' },
        { action: 'project_tabs', platform: 'mac', key: null },
      ],
      true,
    );
    show({ inApp: false, keymap });
    expect(rowsOf('keys-app')).toEqual([
      ['i', 'Add to the inbox'],
      ['?', 'This list'],
    ]);
  });

  it('closed: not shown, nothing asked', () => {
    const asked = vi.fn();
    mockIPC(asked);
    show({ open: false });
    expect(document.querySelector('#keys-overlay.open')).toBeNull();
    expect(asked).not.toHaveBeenCalled();
  });

  it('Close closes it', async () => {
    mockIPC(() => MENUS);
    const { onclose } = show({});
    await fireEvent.click(within(document.querySelector('#keys-panel')!).getByRole('button', { name: 'Close' }));
    expect(onclose).toHaveBeenCalled();
  });
});
