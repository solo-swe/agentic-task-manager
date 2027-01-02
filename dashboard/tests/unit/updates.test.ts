import { beforeEach, describe, expect, it, vi } from 'vitest';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({
  invoke,
  Channel: class {
    onmessage: (m: unknown) => void = () => {};
  },
}));

const { appCheckout, checkAppUpdate, installAppUpdate, restartApp } = await import('../../src/lib/api/updates');

describe('the app’s checkout (ATM-1497)', () => {
  beforeEach(() => invoke.mockReset());

  it.each([
    ['a build of a branch', async () => 'main.4499dac', 'main.4499dac'],
    ['a release', async () => null, null],
    ['an empty one', async () => '', null],
    ['an app that can’t say', () => Promise.reject(new Error('no command')), null],
  ])('%s is answered as %s', async (_, answer, expected) => {
    invoke.mockImplementationOnce(answer);
    expect(await appCheckout()).toBe(expected);
    expect(invoke).toHaveBeenLastCalledWith('checkout');
  });
});

describe('the app’s update check (T-483)', () => {
  beforeEach(() => invoke.mockReset());

  it.each([
    { status: 'available', update: { version: '0.42.0', current_version: '0.41.0', notes: 'New things' } },
    { status: 'up_to_date', current_version: '0.41.0' },
    { status: 'not_updatable', current_version: '0.41.0' },
  ])('the app’s answer as it is: $status', async (answer) => {
    invoke.mockResolvedValueOnce(answer);
    expect(await checkAppUpdate()).toEqual(answer);
    expect(invoke).toHaveBeenLastCalledWith('check_update');
  });

  it('a failed check is unknown, with why (its message, or as text), and logged', async () => {
    const log = vi.spyOn(console, 'error').mockImplementation(() => {});
    invoke.mockRejectedValueOnce({ kind: 'failed', message: 'the latest release couldn’t be read: offline' });
    expect(await checkAppUpdate()).toEqual({
      status: 'unknown',
      error: 'the latest release couldn’t be read: offline',
    });
    invoke.mockRejectedValueOnce('no app');
    expect(await checkAppUpdate()).toEqual({ status: 'unknown', error: 'no app' });
    expect(log).toHaveBeenCalledTimes(2);
    log.mockRestore();
  });
});

describe('the app’s update install (T-526)', () => {
  beforeEach(() => invoke.mockReset());

  it('hands the app a channel for its progress and says it installed', async () => {
    const seen: unknown[] = [];
    invoke.mockImplementationOnce(async (...all: unknown[]) => {
      const args = all[1] as { progress: { onmessage: (m: unknown) => void } };
      args.progress.onmessage({ step: 'downloading', downloaded: 1, total: 2 });
      args.progress.onmessage({ step: 'installing' });
      return true;
    });
    expect(await installAppUpdate((p) => seen.push(p))).toEqual({ installed: true });
    expect(invoke.mock.calls[0][0]).toBe('install_update');
    expect(seen).toEqual([{ step: 'downloading', downloaded: 1, total: 2 }, { step: 'installing' }]);
  });

  it('nothing to install, and a failure with its message or as text', async () => {
    invoke.mockResolvedValueOnce(false);
    expect(await installAppUpdate(() => {})).toEqual({ installed: false });
    invoke.mockRejectedValueOnce({ kind: 'failed', message: 'the signature does not verify' });
    expect(await installAppUpdate(() => {})).toEqual({ error: 'the signature does not verify' });
    invoke.mockRejectedValueOnce('offline');
    expect(await installAppUpdate(() => {})).toEqual({ error: 'offline' });
  });

  it('the restart is its own command, and a failure only logged', async () => {
    const log = vi.spyOn(console, 'error').mockImplementation(() => {});
    invoke.mockResolvedValueOnce(null);
    await restartApp();
    expect(invoke).toHaveBeenLastCalledWith('restart_app');
    invoke.mockRejectedValueOnce('no');
    await restartApp();
    expect(log).toHaveBeenCalled();
    log.mockRestore();
  });
});
