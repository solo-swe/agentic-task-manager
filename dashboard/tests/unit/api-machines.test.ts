import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

// ATM-1037: the machines' commands as the page calls them, the app's answers faked; a Channel that keeps its listener
const app = vi.hoisted(() => ({ inApp: true, invoke: vi.fn() }));
vi.mock('../../src/lib/api/http', () => ({
  get inApp() {
    return app.inApp;
  },
}));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: app.invoke,
  Channel: class {
    onmessage: (m: unknown) => void = () => {};
  },
}));

const { SUGGESTIONS_WAIT_MS, addMachine, machineSuggestions, renameMachine } =
  await import('../../src/lib/api/machines');

beforeEach(() => {
  app.inApp = true;
  app.invoke.mockReset();
});
afterEach(() => vi.useRealTimers());

describe('the dialog’s suggestions', () => {
  it('are the app’s, those without a host left out', async () => {
    app.invoke.mockResolvedValueOnce({
      suggestions: [{ host: 'box', source: 'ssh_config' }, { source: 'ssh_config' }, null],
    });
    expect(await machineSuggestions()).toEqual([{ host: 'box', source: 'ssh_config' }]);
    expect(app.invoke).toHaveBeenCalledWith('machine_suggestions');
  });

  it.each([
    ['a malformed answer', () => app.invoke.mockResolvedValueOnce({ suggestions: 'box' })],
    ['a failure', () => app.invoke.mockRejectedValueOnce(new Error('no'))],
  ])('are none on %s', async (_, answer) => {
    answer();
    expect(await machineSuggestions()).toEqual([]);
  });

  it('are none when they come later than the dialog waits', async () => {
    vi.useFakeTimers();
    app.invoke.mockReturnValueOnce(new Promise(() => {}));
    const asked = machineSuggestions();
    await vi.advanceTimersByTimeAsync(SUGGESTIONS_WAIT_MS);
    expect(await asked).toEqual([]);
  });

  it('are none in the browser, the app not asked', async () => {
    app.inApp = false;
    expect(await machineSuggestions()).toEqual([]);
    expect(app.invoke).not.toHaveBeenCalled();
  });
});

describe('adding a machine', () => {
  const form = { host: 'box', user: 'me' };

  it('is added, its states told meanwhile', async () => {
    const told: unknown[] = [];
    app.invoke.mockImplementationOnce(async (_command, args: { channel: { onmessage: (m: unknown) => void } }) => {
      args.channel.onmessage({ state: { kind: 'connecting' }, words: 'Connecting to box…' });
      return { outcome: 'added', machine: { id: 'box', name: 'box', host: 'box' }, version: '0.50.0' };
    });
    expect(await addMachine(form, null, (n) => told.push(n))).toEqual({
      ok: true,
      outcome: 'added',
      machine: { id: 'box', name: 'box', host: 'box' },
      version: '0.50.0',
    });
    expect(told).toEqual([{ state: { kind: 'connecting' }, words: 'Connecting to box…' }]);
    expect(app.invoke).toHaveBeenCalledWith('add_machine', expect.objectContaining({ form, fingerprint: null }));
  });

  it('asks for a new host key to be confirmed, and trusts the one confirmed', async () => {
    app.invoke.mockResolvedValueOnce({ outcome: 'host_key_unknown', fingerprint: 'SHA256:abc' });
    expect(await addMachine(form, null, () => {})).toEqual({
      ok: true,
      outcome: 'host_key_unknown',
      fingerprint: 'SHA256:abc',
    });
    app.invoke.mockResolvedValueOnce({ outcome: 'added', machine: { id: 'box' }, version: '0.50.0' });
    await addMachine(form, 'SHA256:abc', () => {});
    expect(app.invoke).toHaveBeenLastCalledWith('add_machine', expect.objectContaining({ fingerprint: 'SHA256:abc' }));
  });

  it.each([
    ['its message', { kind: 'failed', message: 'box refused the login' }, 'box refused the login'],
    ['as text', 'no app', 'no app'],
  ])('fails with why: %s', async (_, error, message) => {
    app.invoke.mockRejectedValueOnce(error);
    expect(await addMachine(form, null, () => {})).toEqual({ ok: false, message });
  });

  it('is the app’s only', async () => {
    app.inApp = false;
    expect(await addMachine(form, null, () => {})).toEqual({
      ok: false,
      message: 'A machine is added in the atm app.',
    });
    expect(app.invoke).not.toHaveBeenCalled();
  });
});

describe('renaming a machine', () => {
  it('is the app’s command, or why not', async () => {
    app.invoke.mockResolvedValueOnce({});
    expect(await renameMachine('box', 'Build box')).toEqual({ ok: true });
    expect(app.invoke).toHaveBeenCalledWith('rename_machine', { machine: 'box', name: 'Build box' });
    app.invoke.mockRejectedValueOnce({ kind: 'invalid', message: 'a name can’t be empty' });
    expect(await renameMachine('box', ' ')).toEqual({ ok: false, message: 'a name can’t be empty' });
  });
});
