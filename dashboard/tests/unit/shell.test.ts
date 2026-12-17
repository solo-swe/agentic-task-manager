import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  appShell,
  closeWindow,
  minimizeWindow,
  NO_SHELL,
  onBarMouseDown,
  openUrl,
  openWindow,
  pageDrawsFrame,
  reloadWindow,
  resetAppShell,
  reportNeedsYou,
  restoredTabs,
  saveTabs,
  setWindowTitle,
} from '../../src/lib/api/shell';
import { FakeLink } from './dom.fakes';

describe('the app’s window (T-511)', () => {
  afterEach(() => {
    clearMocks();
    resetAppShell();
    vi.restoreAllMocks();
  });

  it('asks for the shell once', async () => {
    const asked: string[] = [];
    mockIPC((command) => {
      asked.push(command);
      return { system_menu_bar: true, system_window_buttons: true, system_title_bar: false };
    });
    const macos = { system_menu_bar: true, system_window_buttons: true, system_title_bar: false };
    expect(await appShell()).toEqual(macos);
    expect(await appShell()).toEqual(macos);
    expect(asked).toEqual(['shell']);
  });

  it('the page draws the window’s frame only when the system draws none of it (ATM-1026)', () => {
    const shell = (system_window_buttons: boolean, system_title_bar: boolean) => ({
      system_menu_bar: false,
      system_window_buttons,
      system_title_bar,
    });
    expect(pageDrawsFrame(NO_SHELL)).toBe(true);
    // Linux
    expect(pageDrawsFrame(shell(false, false))).toBe(true);
    // macOS: its buttons over the page
    expect(pageDrawsFrame(shell(true, false))).toBe(false);
    // Windows: its title bar above the page
    expect(pageDrawsFrame(shell(false, true))).toBe(false);
  });

  it('the tabs it comes back with are the dashboard’s pages only; keeping them and the badge (T-518)', async () => {
    const calls: [string, unknown][] = [];
    let answer: unknown = { addresses: ['/projects/a', 'https://example.com', '/board'], active: 2 };
    mockIPC((command, args) => {
      calls.push([command, args]);
      return command === 'restored_tabs' ? answer : null;
    });
    expect(await restoredTabs()).toEqual({
      addresses: ['/projects/a', '/board'],
      active: 1,
      pinned: 0,
      active_pinned: null,
    });
    // The pinned ones (ATM-808): one dropped (not a page) is no longer counted among them
    answer = { addresses: ['/board', '//example.com', '/projects/a', '/list'], active: 0, pinned: 3 };
    expect(await restoredTabs()).toEqual({
      addresses: ['/board', '/projects/a', '/list'],
      active: 0,
      pinned: 2,
      active_pinned: null,
    });
    answer = { addresses: ['//example.com'], active: 0 };
    expect(await restoredTabs()).toBeNull();
    // ATM-842: no open tab of its own, but its workspace (the pinned ones are the app's): kept, with its workspace
    answer = { addresses: [], active: 0, workspace: 'work', active_pinned: 1 };
    expect(await restoredTabs()).toEqual({
      addresses: [],
      active: 0,
      pinned: 0,
      workspace: 'work',
      active_pinned: 1,
    });
    answer = null;
    expect(await restoredTabs()).toBeNull();
    await saveTabs({ addresses: ['/board'], active: 0 });
    const choice = { review: true, code_reviews: false, blocked: true, together: false, active_sprint_only: true };
    await reportNeedsYou('work', choice, true, false);
    expect(calls.slice(5)).toEqual([
      ['save_tabs', { tabs: { addresses: ['/board'], active: 0 } }],
      ['needs_you', { workspace: 'work', choice, badge: true, notify: false }],
    ]);
    // A failure is only logged
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    mockIPC(() => {
      throw new Error('no');
    });
    expect(await restoredTabs()).toBeNull();
    await saveTabs({ addresses: ['/'], active: 0 });
    await reportNeedsYou('default', choice, true, true);
    expect(logged).toHaveBeenCalledTimes(3);
  });

  it('a Reload is the app’s (ATM-584); when the app can’t, the page reloads as it is, the failure logged', async () => {
    const asked: string[] = [];
    mockIPC((command) => {
      asked.push(command);
      return null;
    });
    const fallback = vi.fn();
    await reloadWindow(fallback);
    expect(asked).toEqual(['reload_window']);
    expect(fallback).not.toHaveBeenCalled();
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    mockIPC(() => {
      throw new Error('no window');
    });
    await reloadWindow(fallback);
    expect(fallback).toHaveBeenCalledOnce();
    expect(logged).toHaveBeenCalledOnce();
  });

  it('draws its own shell when the app can’t say', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    mockIPC(() => {
      throw new Error('no such command');
    });
    expect(await appShell()).toEqual(NO_SHELL);
  });

  it('sets the window’s title, and a failure is only logged', async () => {
    const titles: unknown[] = [];
    mockIPC((command, args) => {
      if (command === 'set_title') titles.push((args as { title: string }).title);
    });
    await setWindowTitle('atm (2)');
    expect(titles).toEqual(['atm (2)']);

    clearMocks();
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    mockIPC(() => {
      throw new Error('no window');
    });
    await setWindowTitle('atm');
    expect(logged).toHaveBeenCalled();
  });

  describe('a press on a bar', () => {
    /** The bar the listener is on, faked: its band on the page, 40 high */
    class FakeBar {
      getBoundingClientRect() {
        return { top: 0, bottom: 40 };
      }
    }
    /** What was pressed, faked: a control (it is its own closest control) or the bar's free space (none) */
    const control = new FakeLink();
    const space = new FakeLink({}, null);
    /** A mouse-down on `target` (`button`, the click's `detail`, at `clientY`), with the bar as its listener's element
     * or none; whether it was kept from the page */
    function press(target: FakeLink, init: { detail?: number; button?: number; clientY?: number; bar?: boolean } = {}) {
      const e = {
        target,
        currentTarget: init.bar === false ? null : new FakeBar(),
        button: init.button ?? 0,
        detail: init.detail ?? 1,
        clientY: init.clientY ?? 20,
        preventDefault: vi.fn(),
      };
      onBarMouseDown(e as unknown as MouseEvent);
      return e.preventDefault.mock.calls.length > 0;
    }
    const settled = async () => {
      await Promise.resolve();
      await Promise.resolve();
    };

    afterEach(() => vi.unstubAllGlobals());

    it('drags the window from its free space, maximizes it on a double click, and leaves its controls alone', async () => {
      vi.stubGlobal('Element', FakeBar);
      const asked: string[] = [];
      mockIPC((command) => void asked.push(command));
      expect(press(space)).toBe(true);
      expect(press(space, { detail: 2 })).toBe(true);
      expect(press(control)).toBe(false);
      for (const part of ['button', 'a', 'input', '[role="menuitem"]', '[role="tab"]', '[data-no-drag]'])
        expect(control.closestAsked).toContain(part);
      // Another button than the main one
      expect(press(space, { button: 2 })).toBe(false);
      await settled();
      expect(asked).toEqual(['start_dragging', 'toggle_maximize']);
    });

    // ATM-863: a popover the bar holds is drawn below its band; a press there is the popover's, never a drag
    it('a press outside the bar’s band (on a popover it holds) is left to the page; a listener off an element drags', async () => {
      vi.stubGlobal('Element', FakeBar);
      const asked: string[] = [];
      mockIPC((command) => void asked.push(command));
      expect(press(space, { clientY: 120 })).toBe(false);
      expect(press(space, { clientY: -1 })).toBe(false);
      expect(press(space, { clientY: 40 })).toBe(true);
      expect(press(space, { clientY: 120, bar: false })).toBe(true);
      await settled();
      expect(asked).toEqual(['start_dragging', 'start_dragging']);
    });
  });

  it('minimizes and closes the window; a failure is only logged', async () => {
    const asked: string[] = [];
    mockIPC((command) => void asked.push(command));
    await minimizeWindow();
    await closeWindow();
    expect(asked).toEqual(['minimize', 'close_window']);

    clearMocks();
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    mockIPC(() => {
      throw new Error('no window');
    });
    await minimizeWindow();
    expect(logged).toHaveBeenCalled();
  });

  it('hands an external link to the app, and only logs a refusal (T-551)', async () => {
    const calls: [string, unknown][] = [];
    mockIPC((command, args) => void calls.push([command, args]));
    await openUrl('https://compmd.dev/');
    expect(calls).toEqual([['open_url', { url: 'https://compmd.dev/' }]]);

    clearMocks();
    const logged = vi.spyOn(console, 'error').mockImplementation(() => {});
    mockIPC(() => {
      throw { kind: 'refused', message: 'not file:' };
    });
    await openUrl('file:///etc/passwd');
    expect(logged).toHaveBeenCalled();
  });

  it('opens a window only at one of the dashboard’s pages', async () => {
    const opened: unknown[] = [];
    mockIPC((command, args) => {
      if (command === 'open_window') opened.push((args as { address: string }).address);
    });
    expect(await openWindow('/projects/abc/list?task=T-1')).toBe(true);
    for (const address of ['https://example.com', '/api/projects', '//example.com/x', '/projects/a#x'])
      expect(await openWindow(address), address).toBe(false);
    expect(opened).toEqual(['/projects/abc/list?task=T-1']);

    clearMocks();
    vi.spyOn(console, 'error').mockImplementation(() => {});
    mockIPC(() => {
      throw new Error('refused');
    });
    expect(await openWindow('/board')).toBe(false);
  });
});
