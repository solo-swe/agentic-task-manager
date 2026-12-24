import { beforeEach, describe, expect, it, vi } from 'vitest';
import { API_VERSION, type MachineNotice } from '$generated/api';

// ATM-1039: the workspace's machines' connections, their watches and Retry now faked
const f = vi.hoisted(() => ({
  told: new Map<string, (n: MachineNotice) => void>(),
  ended: [] as string[],
  retry: vi.fn(),
  connected: vi.fn(),
  facts: vi.fn(),
  api: vi.fn(),
}));
vi.mock('../../src/lib/api/machines', () => ({
  watchMachine: (machine: string, onNotice: (n: MachineNotice) => void) => {
    f.told.set(machine, onNotice);
    return () => void f.ended.push(machine);
  },
  retryMachine: f.retry,
  machineFacts: f.facts,
}));
vi.mock('../../src/lib/api/remote', () => ({ setMachineConnected: f.connected, setMachineApi: f.api }));

const { machineLinks } = await import('../../src/lib/machines/links.svelte');

beforeEach(() => {
  f.told.clear();
  f.ended = [];
  f.retry.mockReset();
  f.connected.mockReset();
  f.facts.mockReset().mockResolvedValue(null);
  f.api.mockReset();
  machineLinks.states = {};
  machineLinks.problem = null;
});

describe('the machines’ connections', () => {
  it('each watched is kept as told, when, and the transport told whether it is connected; ended, every watch ends', () => {
    vi.useFakeTimers({ now: 1_000_000 });
    const end = machineLinks.watch(['box', 'mini']);
    f.told.get('box')!({ machine: 'box', state: { kind: 'offline' }, words: 'box offline' });
    vi.setSystemTime(1_002_000);
    f.told.get('mini')!({ machine: 'mini', state: { kind: 'connected' }, words: null });
    vi.useRealTimers();
    expect(machineLinks.of('box')).toEqual({ state: { kind: 'offline' }, words: 'box offline', toldAt: 1_000_000 });
    expect(machineLinks.of('mini')?.toldAt).toBe(1_002_000);
    expect(machineLinks.of('mini')?.state.kind).toBe('connected');
    expect(machineLinks.of('other')).toBeUndefined();
    expect(f.connected.mock.calls).toEqual([
      ['box', false],
      ['mini', true],
    ]);
    end();
    expect(f.ended).toEqual(['box', 'mini']);
  });

  it('each new connection asks atm there its change API, for the transport (ATM-1196); one that can’t say, nothing', async () => {
    f.facts.mockResolvedValue({ version: '0.60.0', os: 'linux', arch: 'x86_64', api: '2.1' });
    machineLinks.watch(['box', 'mini']);
    const connected = { machine: 'box', state: { kind: 'connected' }, words: null } as MachineNotice;
    f.told.get('box')!(connected);
    // Told again while connected: not asked again
    f.told.get('box')!(connected);
    await vi.waitFor(() => expect(f.api).toHaveBeenCalledWith('box', '2.1'));
    expect(f.facts.mock.calls).toEqual([['box']]);
    // Offline then connected again: a new connection, asked again
    f.told.get('box')!({ machine: 'box', state: { kind: 'offline' }, words: null });
    f.told.get('box')!(connected);
    await vi.waitFor(() => expect(f.facts).toHaveBeenCalledTimes(2));
    f.facts.mockResolvedValueOnce(null);
    f.told.get('mini')!({ machine: 'mini', state: { kind: 'connected' }, words: null });
    await vi.waitFor(() => expect(f.facts).toHaveBeenCalledTimes(3));
    expect(f.api.mock.calls.map(([machine]) => machine)).toEqual(['box', 'box']);
  });

  it('each machine’s fit once its atm says its API (ATM-1241): none before; one that says none is older', async () => {
    machineLinks.fits = {};
    machineLinks.watch(['box', 'old', 'new', 'quiet']);
    const answers: Record<string, string | null> = { box: API_VERSION, old: '3.0', new: '99.0', quiet: null };
    f.facts.mockImplementation(async (machine: string) => ({ api: answers[machine] }));
    expect(machineLinks.fits.box).toBeUndefined();
    for (const machine of Object.keys(answers))
      f.told.get(machine)!({ machine, state: { kind: 'connected' }, words: null } as MachineNotice);
    await vi.waitFor(() => expect(Object.keys(machineLinks.fits)).toHaveLength(4));
    expect(Object.keys(answers).map((m) => machineLinks.fits[m])).toEqual([
      'compatible',
      'server-older',
      'server-newer',
      'server-older',
    ]);
  });

  it('Retry now: a new connection, the watches started again; a refusal says why until the next', async () => {
    const before = machineLinks.generation;
    f.retry.mockResolvedValueOnce({ ok: false, message: 'no machine box' });
    await machineLinks.retry('box');
    expect(f.retry).toHaveBeenCalledWith('box');
    expect([machineLinks.generation, machineLinks.problem]).toEqual([before + 1, 'no machine box']);
    f.retry.mockResolvedValueOnce({ ok: true });
    await machineLinks.retry('box');
    expect([machineLinks.generation, machineLinks.problem]).toEqual([before + 2, null]);
  });
});
