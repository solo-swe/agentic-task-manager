import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { MachineLinkNotice } from '../../src/lib/api/machines';

// ATM-1039: the workspace's machines' connections, their watches and Retry now faked
const f = vi.hoisted(() => ({
  told: new Map<string, (n: MachineLinkNotice) => void>(),
  ended: [] as string[],
  retry: vi.fn(),
  connected: vi.fn(),
}));
vi.mock('../../src/lib/api/machines', () => ({
  watchMachine: (machine: string, onNotice: (n: MachineLinkNotice) => void) => {
    f.told.set(machine, onNotice);
    return () => void f.ended.push(machine);
  },
  retryMachine: f.retry,
}));
vi.mock('../../src/lib/api/remote', () => ({ setMachineConnected: f.connected }));

const { machineLinks } = await import('../../src/lib/machines/links.svelte');

beforeEach(() => {
  f.told.clear();
  f.ended = [];
  f.retry.mockReset();
  f.connected.mockReset();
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
