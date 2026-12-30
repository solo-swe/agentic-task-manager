import { fireEvent, render } from '@testing-library/svelte';
import { tick } from 'svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { defaultCustomization, type Customization } from '../../src/lib/customization';

const api = vi.hoisted(() => ({ saved: [] as Customization[] }));
vi.mock('../../src/lib/api/customization', () => ({
  loadCustomization: async () => null,
  saveCustomization: async (c: Customization) => {
    api.saved.push(c);
    return { ok: true, snapshot: { customization: c, revision: `r${api.saved.length}` } };
  },
}));

const { customization } = await import('../../src/lib/customization.svelte');
const KeysSection = (await import('../../src/lib/settings/KeysSection.svelte')).default;

const settle = async () => {
  for (let i = 0; i < 5; i++) await tick();
};
const field = (container: HTMLElement, action: string) =>
  container.querySelector<HTMLButtonElement>(`#key-${action} .key-field`)!;
const shown = (container: HTMLElement, action: string) => field(container, action).textContent?.trim();
const lastKeys = () => api.saved.at(-1)?.keys;

async function record(container: HTMLElement, action: string, init: KeyboardEventInit) {
  await fireEvent.click(field(container, action));
  await fireEvent.keyDown(field(container, action), init);
  await settle();
}

beforeEach(() => {
  api.saved = [];
  customization.value = defaultCustomization();
});

describe('Settings ▸ Keys (docs/keyboard-shortcuts-design.md §3.8)', () => {
  it('every action grouped as the menus are, then the numbers and the pages’ own, each with its key here', () => {
    const { container } = render(KeysSection);
    expect([...container.querySelectorAll('h2.settings-label')].map((h) => h.textContent)).toEqual([
      'File',
      'Edit',
      'View',
      'Go',
      'Window',
      'Help',
      'Numbers',
      'On every page',
      'On a code review',
    ]);
    expect(shown(container, 'reload')).toBe('Ctrl+R');
    expect(shown(container, 'project_tabs')).toBe('Ctrl+Shift 1–9');
    expect(shown(container, 'add_to_inbox')).toBe('q');
  });

  it('the keys that can’t change said after the list: the arrows, Enter, Esc and Tab (ATM-1433)', () => {
    const { container } = render(KeysSection);
    const fixed = container.querySelector('#keys-fixed')!;
    expect(fixed.previousElementSibling).toHaveClass('key-settings');
    for (const key of ['arrows', 'Enter', 'Esc', 'Tab']) expect(fixed).toHaveTextContent(key);
  });

  it('one grid for every group, so each column lines up down the whole list (ATM-1426)', () => {
    const { container } = render(KeysSection);
    expect(container.querySelectorAll('table.key-settings')).toHaveLength(1);
    const rows = [...container.querySelectorAll('tr[id^="key-"]')];
    expect(rows.length).toBeGreaterThan(9);
    for (const row of rows) {
      const cells = [...row.children];
      expect(cells).toHaveLength(3);
      ['key-does', 'key-field-cell', 'key-actions'].forEach((c, i) =>
        expect(cells[i].classList.contains(c)).toBe(true),
      );
    }
    const headings = [...container.querySelectorAll('tr.key-group th')];
    expect(headings).toHaveLength(9);
    expect(headings.every((h) => h.getAttribute('colspan') === '3')).toBe(true);
  });

  it('a key pressed is set and kept for this family; the press goes no further than the field', async () => {
    const { container } = render(KeysSection);
    const elsewhere = vi.fn();
    window.addEventListener('keydown', elsewhere);
    await record(container, 'reload', { key: 'j', code: 'KeyJ', ctrlKey: true });
    window.removeEventListener('keydown', elsewhere);
    expect(lastKeys()).toEqual([{ action: 'reload', platform: 'others', key: 'CmdOrCtrl+J' }]);
    expect(shown(container, 'reload')).toBe('Ctrl+J');
    expect(elsewhere).not.toHaveBeenCalled();
  });

  it('modifiers alone wait for the key; Esc stops without a change', async () => {
    const { container } = render(KeysSection);
    await record(container, 'reload', { key: 'Control', code: 'ControlLeft', ctrlKey: true });
    expect(field(container, 'reload')).toHaveTextContent('Press the new key…');
    await fireEvent.keyDown(field(container, 'reload'), { key: 'Escape', code: 'Escape' });
    await settle();
    expect(shown(container, 'reload')).toBe('Ctrl+R');
    expect(api.saved).toEqual([]);
  });

  it('the numbers as a pair of modifiers, recorded with a digit', async () => {
    const { container } = render(KeysSection);
    await record(container, 'project_tabs', { key: '#', code: 'Digit3', shiftKey: true });
    expect(lastKeys()).toEqual([{ action: 'project_tabs', platform: 'others', key: 'Shift' }]);
    expect(shown(container, 'project_tabs')).toBe('Shift 1–9');
  });

  it('the project switcher’s pair is the sidebar’s, Ctrl, by default (CR-651), and another numbers pair can’t take it', async () => {
    const { container } = render(KeysSection);
    expect(shown(container, 'switcher_entries')).toBe('Ctrl 0–9');
    expect(shown(container, 'sidebar_entries')).toBe('Ctrl 1–9');
    await record(container, 'project_tabs', { key: '3', code: 'Digit3', ctrlKey: true });
    expect(container.querySelector('#key-refused')).toHaveTextContent('entries');
    expect(api.saved).toEqual([]);
  });

  it('another action’s key is refused, saying whose; Move it here gives it this one, the other none', async () => {
    const { container } = render(KeysSection);
    await record(container, 'reload', { key: 'w', code: 'KeyW', ctrlKey: true });
    expect(container.querySelector('#key-refused')).toHaveTextContent('Ctrl+W Close Tab has this key.');
    expect(api.saved).toEqual([]);
    await fireEvent.click(container.querySelector('#key-move-here')!);
    await settle();
    expect(lastKeys()).toEqual([
      { action: 'close_tab', platform: 'others', key: null },
      { action: 'reload', platform: 'others', key: 'CmdOrCtrl+W' },
    ]);
    expect(container.querySelector('#key-refused')).toBeNull();
    expect(shown(container, 'close_tab')).toBe('None');
  });

  it.each([
    ['the system’s', { key: 'F4', code: 'F4', altKey: true }, 'The system takes this key before any app.'],
    ['one the page needs', { key: 'Enter', code: 'Enter' }, 'The page needs Esc, Enter, Tab and the arrows alone.'],
    ['a menu’s mnemonic', { key: 'k', code: 'KeyK', altKey: true }, 'Alt and a letter or digit opens the menus.'],
    ['AltGr', { key: 'k', code: 'KeyK', altKey: true, ctrlKey: true }, 'Ctrl+Alt is AltGr'],
  ])('%s is refused, saying why, with nothing to move', async (_, init, why) => {
    const { container } = render(KeysSection);
    await record(container, 'review_viewed', init);
    expect(container.querySelector('#key-refused')).toHaveTextContent(why);
    expect(container.querySelector('#key-move-here')).toBeNull();
    expect(api.saved).toEqual([]);
  });

  it('× takes a key away; Reset gives back the default; Reset all every change here, the other family’s kept', async () => {
    customization.value = {
      ...defaultCustomization(),
      keys: [
        { action: 'find', platform: 'others', key: 'F3' },
        { action: 'find', platform: 'mac', key: 'CmdOrCtrl+G' },
      ],
    };
    const { container } = render(KeysSection);
    expect(shown(container, 'find')).toBe('F3');
    await fireEvent.click(container.querySelector('#key-reload .key-clear')!);
    await settle();
    expect(shown(container, 'reload')).toBe('None');
    await fireEvent.click(container.querySelector('#key-reload .key-reset')!);
    await settle();
    expect(shown(container, 'reload')).toBe('Ctrl+R');
    expect(container.querySelector<HTMLButtonElement>('#key-reload .key-reset')!.disabled).toBe(true);
    await fireEvent.click(container.querySelector('#keys-reset-all')!);
    await settle();
    expect(lastKeys()).toEqual([{ action: 'find', platform: 'mac', key: 'CmdOrCtrl+G' }]);
    expect(shown(container, 'find')).toBe('Ctrl+F');
    expect(container.querySelector<HTMLButtonElement>('#keys-reset-all')!.disabled).toBe(true);
  });

  it('in a browser, a key the browser takes is marked in the app only', () => {
    const { container } = render(KeysSection);
    expect(container.querySelector('#key-close_tab .key-app-only')).toHaveTextContent('in the app only');
    expect(container.querySelector('#key-reload .key-app-only')).toBeNull();
  });
});
