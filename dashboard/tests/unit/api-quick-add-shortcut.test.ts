import { beforeEach, describe, expect, it, vi } from 'vitest';

// The quick add's system-wide shortcut as the app keeps it (lib/api/quick-add-shortcut.ts, ATM-1173): its two
// commands, a fake recording what it was asked
const app = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: app.invoke, isTauri: () => false }));

const { quickAddShortcut, setQuickAddShortcut } = await import('../../src/lib/api/quick-add-shortcut');

beforeEach(() => {
  app.invoke.mockReset();
  vi.spyOn(console, 'error').mockImplementation(() => {});
});

describe('quickAddShortcut', () => {
  it('the app’s answer; none when it can’t say', async () => {
    app.invoke.mockResolvedValueOnce('control+alt+Space');
    expect(await quickAddShortcut()).toBe('control+alt+Space');
    expect(app.invoke).toHaveBeenCalledWith('quick_add_shortcut');
    app.invoke.mockRejectedValueOnce(new Error('gone'));
    expect(await quickAddShortcut()).toBeNull();
  });
});

describe('setQuickAddShortcut', () => {
  it('the shortcut set, as the app gives it back', async () => {
    app.invoke.mockResolvedValueOnce('shift+control+KeyK');
    expect(await setQuickAddShortcut('Control+Shift+KeyK')).toEqual({ ok: true, shortcut: 'shift+control+KeyK' });
    expect(app.invoke).toHaveBeenCalledWith('set_quick_add_shortcut', { shortcut: 'Control+Shift+KeyK' });
  });

  it('a refusal’s message, or a plain one when it has none', async () => {
    app.invoke.mockRejectedValueOnce({ kind: 'refused', message: 'another app may use it' });
    expect(await setQuickAddShortcut('Control+Alt+Space')).toEqual({ ok: false, message: 'another app may use it' });
    app.invoke.mockRejectedValueOnce('broken');
    expect(await setQuickAddShortcut('Control+Alt+Space')).toEqual({
      ok: false,
      message: 'The app couldn’t set the shortcut.',
    });
  });
});
