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

const {
  SUGGESTIONS_WAIT_MS,
  addMachine,
  addRemoteProjects,
  listMachines,
  machineCatalog,
  machineFacts,
  machineSuggestions,
  machinesInUse,
  removeMachine,
  renameMachine,
  retryMachine,
  watchMachine,
} = await import('../../src/lib/api/machines');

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

describe('a machine’s projects (ATM-1038)', () => {
  it('lists the machines, those without an ID or name left out; none on a failure or in the browser', async () => {
    app.invoke.mockResolvedValueOnce({ machines: [{ id: 'box', name: 'Box', host: 'box.lan' }, { id: 'x' }, null] });
    expect(await listMachines()).toEqual([{ id: 'box', name: 'Box', host: 'box.lan' }]);
    expect(app.invoke).toHaveBeenCalledWith('list_machines');
    app.invoke.mockResolvedValueOnce({ machines: 'box' });
    expect(await listMachines()).toEqual([]);
    app.invoke.mockRejectedValueOnce(new Error('no'));
    expect(await listMachines()).toEqual([]);
    app.inApp = false;
    expect(await listMachines()).toEqual([]);
  });

  it('reads a machine’s catalog for a workspace here, or says why not', async () => {
    app.invoke.mockResolvedValueOnce({ workspaces: [] });
    expect(await machineCatalog('box', 'work')).toEqual({ ok: true, answer: { workspaces: [] } });
    expect(app.invoke).toHaveBeenCalledWith('machine_projects', { machine: 'box', workspace: 'work' });
    app.invoke.mockRejectedValueOnce({ kind: 'failed', message: 'box: offline' });
    expect(await machineCatalog('box', 'work')).toEqual({ ok: false, message: 'box: offline' });
    app.inApp = false;
    expect(await machineCatalog('box', 'work')).toEqual({
      ok: false,
      message: 'Another machine’s projects are added in the atm app.',
    });
  });

  it('adds some projects of a machine’s workspace, or all of it, saying how many were new', async () => {
    const projects = [{ id: 'atm', name: 'ATM', path: '/src/atm' }];
    app.invoke.mockResolvedValueOnce({ added: 1 });
    expect(await addRemoteProjects('work', 'box', 'default', projects)).toEqual({ ok: true, added: 1 });
    expect(app.invoke).toHaveBeenCalledWith('add_remote_projects', {
      workspace: 'work',
      machine: 'box',
      serverWorkspace: 'default',
      projects,
    });
    app.invoke.mockResolvedValueOnce({});
    expect(await addRemoteProjects('work', 'box', 'default', null)).toEqual({ ok: true, added: 0 });
    app.invoke.mockRejectedValueOnce({ kind: 'not_found', message: 'no machine box' });
    expect(await addRemoteProjects('work', 'box', 'default', null)).toEqual({ ok: false, message: 'no machine box' });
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

describe('the Workspaces screen’s machines (ATM-1042)', () => {
  it('lists each machine with what reaches it, and the workspaces using them as the app says', async () => {
    const uses = [{ workspace: 'work', entries: [] }];
    app.invoke.mockResolvedValueOnce({
      machines: [
        { id: 'box', name: 'Box', host: 'box.lan', user: 'me', port: 2222, route: 'ssh', added_at: 'x' },
        { id: 'bare', name: 'Bare', port: 'x', user: 3 },
      ],
      uses,
    });
    expect(await machinesInUse()).toEqual({
      machines: [
        { id: 'box', name: 'Box', host: 'box.lan', user: 'me', port: 2222, route: 'ssh' },
        { id: 'bare', name: 'Bare', host: 'bare' },
      ],
      uses,
    });
    app.invoke.mockResolvedValueOnce({ machines: [] });
    expect(await machinesInUse()).toEqual({ machines: [], uses: [] });
    app.invoke.mockRejectedValueOnce(new Error('no'));
    expect(await machinesInUse()).toEqual({ machines: [], uses: [] });
    app.inApp = false;
    expect(await machinesInUse()).toEqual({ machines: [], uses: [] });
  });

  const answer = (status: number, body: unknown) => ({
    status,
    headers: [],
    body: [...new TextEncoder().encode(typeof body === 'string' ? body : JSON.stringify(body))],
  });

  it('asks atm on a machine what it is through its connection: its version and platform', async () => {
    app.invoke.mockResolvedValueOnce(answer(200, { atm: true, version: '0.50.0', os: 'linux', arch: 'aarch64' }));
    expect(await machineFacts('box')).toEqual({ version: '0.50.0', os: 'linux', arch: 'aarch64' });
    expect(app.invoke).toHaveBeenCalledWith('remote_request', {
      machine: 'box',
      request: { method: 'GET', path: '__atm/whoami', headers: [], body: [] },
    });
    // An older atm says no platform
    app.invoke.mockResolvedValueOnce(answer(200, { atm: true, version: '0.49.0' }));
    expect(await machineFacts('box')).toEqual({ version: '0.49.0', os: null, arch: null });
  });

  it.each([
    ['an error status', () => app.invoke.mockResolvedValueOnce(answer(503, { atm: true, version: '1' }))],
    ['something other than atm', () => app.invoke.mockResolvedValueOnce(answer(200, { version: '1' }))],
    ['no version', () => app.invoke.mockResolvedValueOnce(answer(200, { atm: true }))],
    ['not JSON', () => app.invoke.mockResolvedValueOnce(answer(200, '<html>'))],
    ['a failed connection', () => app.invoke.mockRejectedValueOnce({ kind: 'failed', message: 'offline' })],
  ])('knows nothing of it on %s', async (_, given) => {
    given();
    expect(await machineFacts('box')).toBeNull();
  });

  it('removes a machine, saying which workspaces listed it, or why not', async () => {
    app.invoke.mockResolvedValueOnce({ machine: { id: 'box' }, workspaces: ['default', 7, 'work'] });
    expect(await removeMachine('box')).toEqual({ ok: true, workspaces: ['default', 'work'] });
    expect(app.invoke).toHaveBeenCalledWith('remove_machine', { machine: 'box' });
    app.invoke.mockResolvedValueOnce({ machine: { id: 'box' } });
    expect(await removeMachine('box')).toEqual({ ok: true, workspaces: [] });
    app.invoke.mockRejectedValueOnce({ kind: 'not_found', message: 'no machine box' });
    expect(await removeMachine('box')).toEqual({ ok: false, message: 'no machine box' });
  });
});

describe('a machine’s connection (ATM-1039)', () => {
  const settle = async () => {
    for (let i = 0; i < 5; i++) await Promise.resolve();
  };
  /** The channel the app was given by the last subscribe_machine */
  const channel = () => app.invoke.mock.calls.find(([c]) => c === 'subscribe_machine')![1].channel;
  const notice = { machine: 'box', state: { kind: 'offline' }, words: 'box offline' };

  it('is told as the app tells it, until ended, which unsubscribes', async () => {
    app.invoke.mockResolvedValueOnce(7).mockResolvedValue(undefined);
    const told = vi.fn();
    const end = watchMachine('box', told);
    await settle();
    expect(app.invoke).toHaveBeenCalledWith('subscribe_machine', { machine: 'box', channel: expect.anything() });
    channel().onmessage(notice);
    expect(told).toHaveBeenCalledWith(notice);
    end();
    expect(app.invoke).toHaveBeenLastCalledWith('unsubscribe', { id: 7 });
    channel().onmessage(notice);
    expect(told).toHaveBeenCalledTimes(1);
  });

  it('ended before the app answered: unsubscribed once it has, nothing told', async () => {
    let answer!: (id: number) => void;
    app.invoke.mockReturnValueOnce(new Promise((resolve) => (answer = resolve))).mockResolvedValue(undefined);
    const told = vi.fn();
    watchMachine('box', told)();
    answer(9);
    await settle();
    expect(app.invoke).toHaveBeenLastCalledWith('unsubscribe', { id: 9 });
    expect(told).not.toHaveBeenCalled();
  });

  it('one the app can’t watch says why, as a failed state; ended, nothing', async () => {
    app.invoke.mockRejectedValueOnce({ kind: 'not_found', message: 'no machine box' });
    const told = vi.fn();
    watchMachine('box', told);
    await settle();
    expect(told).toHaveBeenCalledWith({
      machine: 'box',
      state: { kind: 'failed', message: 'no machine box' },
      words: 'no machine box',
    });
    app.invoke.mockRejectedValueOnce(new Error('no'));
    const late = vi.fn();
    watchMachine('box', late)();
    await settle();
    expect(late).not.toHaveBeenCalled();
  });

  it('Retry now is the app’s retry_machine, or why not', async () => {
    app.invoke.mockResolvedValueOnce(undefined);
    expect(await retryMachine('box')).toEqual({ ok: true });
    expect(app.invoke).toHaveBeenCalledWith('retry_machine', { machine: 'box' });
    app.invoke.mockRejectedValueOnce({ kind: 'not_found', message: 'no machine box' });
    expect(await retryMachine('box')).toEqual({ ok: false, message: 'no machine box' });
  });
});
