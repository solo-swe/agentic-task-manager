import { fireEvent, render, waitFor } from '@testing-library/svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import QuickAddSettings from '../../src/lib/settings/QuickAddSettings.svelte';

// Settings ▸ General ▸ Quick add (ATM-1173): in the app, the system-wide shortcut shown as people read it, changed by
// pressing a new one, set back by Default, a refusal said; in the browser, a note on q. The app's commands are stubbed
const app = vi.hoisted(() => ({
  inApp: true,
  mac: false,
  shortcut: 'control+alt+Space',
  answer: null as null | { ok: false; message: string },
  set: [] as string[],
}));
vi.mock('../../src/lib/api/http', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/http')>()),
  get inApp() {
    return app.inApp;
  },
}));
vi.mock('../../src/lib/api/shell', async (original) => ({
  ...(await original<typeof import('../../src/lib/api/shell')>()),
  appShell: async () => ({ system_menu_bar: app.mac, system_window_buttons: app.mac, system_title_bar: false }),
}));
vi.mock('../../src/lib/api/quick-add-shortcut', () => ({
  quickAddShortcut: async () => app.shortcut,
  setQuickAddShortcut: async (shortcut: string) => {
    app.set.push(shortcut);
    return app.answer ?? { ok: true, shortcut };
  },
}));

const $ = <T extends Element = HTMLElement>(selector: string) => document.querySelector<T>(selector);

beforeEach(() => {
  app.inApp = true;
  app.mac = false;
  app.shortcut = 'control+alt+Space';
  app.answer = null;
  app.set = [];
});

describe('QuickAddSettings', () => {
  it('shows the shortcut as people read it: Ctrl+Alt+Space, ⌃⌥Space on a Mac; Default is off at the default', async () => {
    render(QuickAddSettings);
    await waitFor(() => expect($('#quick-add-shortcut')).toHaveTextContent('Ctrl+Alt+Space'));
    expect($('#quick-add-shortcut-default')).toBeDisabled();
    document.body.innerHTML = '';
    app.mac = true;
    render(QuickAddSettings);
    await waitFor(() => expect($('#quick-add-shortcut')).toHaveTextContent('⌃⌥Space'));
  });

  it('pressed, it records the next shortcut: modifiers alone wait, a key with them sets it', async () => {
    render(QuickAddSettings);
    const field = $('#quick-add-shortcut')!;
    await waitFor(() => expect(field).toHaveTextContent('Ctrl+Alt+Space'));
    await fireEvent.click(field);
    expect(field).toHaveTextContent('Press the new shortcut');
    await fireEvent.keyDown(field, { key: 'Control', code: 'ControlLeft', ctrlKey: true });
    await fireEvent.keyDown(field, { key: 'k', code: 'KeyK' });
    expect(app.set).toEqual([]);
    await fireEvent.keyDown(field, { key: 'K', code: 'KeyK', ctrlKey: true, shiftKey: true });
    await waitFor(() => expect(field).toHaveTextContent('Ctrl+Shift+K'));
    expect(app.set).toEqual(['Control+Shift+KeyK']);
    expect($('#quick-add-shortcut-default')).not.toBeDisabled();
  });

  it('Esc stops recording, nothing set; a key pressed when not recording does nothing', async () => {
    render(QuickAddSettings);
    const field = $('#quick-add-shortcut')!;
    await waitFor(() => expect(field).toHaveTextContent('Ctrl+Alt+Space'));
    await fireEvent.keyDown(field, { key: 'K', code: 'KeyK', ctrlKey: true });
    await fireEvent.click(field);
    await fireEvent.keyDown(field, { key: 'Escape', code: 'Escape' });
    expect(field).toHaveTextContent('Ctrl+Alt+Space');
    expect(app.set).toEqual([]);
  });

  it('Default sets Ctrl+Alt+Space again', async () => {
    app.shortcut = 'alt+F5';
    render(QuickAddSettings);
    await waitFor(() => expect($('#quick-add-shortcut')).toHaveTextContent('Alt+F5'));
    await fireEvent.click($('#quick-add-shortcut-default')!);
    await waitFor(() => expect($('#quick-add-shortcut')).toHaveTextContent('Ctrl+Alt+Space'));
    expect(app.set).toEqual(['Control+Alt+Space']);
  });

  it('a refusal is said, the shortcut stays as it was', async () => {
    app.answer = { ok: false, message: 'another app may use it' };
    render(QuickAddSettings);
    const field = $('#quick-add-shortcut')!;
    await waitFor(() => expect(field).toHaveTextContent('Ctrl+Alt+Space'));
    await fireEvent.click(field);
    await fireEvent.keyDown(field, { key: 'K', code: 'KeyK', altKey: true });
    await waitFor(() => expect($('#quick-add-shortcut-problem')).toHaveTextContent('another app may use it'));
    expect(field).toHaveTextContent('Ctrl+Alt+Space');
  });

  it('in the browser, a note on q and the app instead', () => {
    app.inApp = false;
    render(QuickAddSettings);
    expect($('#quick-add-browser')).not.toBeNull();
    expect($('#quick-add-shortcut')).toBeNull();
  });
});
