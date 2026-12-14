import { beforeEach, describe, expect, it, vi } from 'vitest';

// ATM-1042: the Workspaces screen's machines, the app's commands stubbed
const api = vi.hoisted(() => ({
  machinesInUse: vi.fn(),
  machineFacts: vi.fn(),
  removeMachine: vi.fn(),
  renameMachine: vi.fn(),
}));
vi.mock('../../src/lib/api/machines', () => api);

const { machineList } = await import('../../src/lib/machines/machine-list.svelte');

const box = { id: 'box', name: 'Box', host: 'box.lan' };
const uses = [
  {
    workspace: 'work',
    entries: [{ machine: 'box', machine_name: 'Box', workspace: 'default', all: true }],
  },
];

beforeEach(async () => {
  for (const f of Object.values(api)) f.mockReset();
  api.machinesInUse.mockResolvedValue({ machines: [box], uses });
  machineList.facts = {};
  machineList.problem = null;
  machineList.notice = null;
  await machineList.load();
});

describe('the machines', () => {
  it('are the app’s, each with the workspaces using it', () => {
    expect(machineList.machines).toEqual([box]);
    expect(machineList.of('box')).toEqual(box);
    expect(machineList.of('other')).toBeUndefined();
    expect(machineList.usesOf('box')).toEqual([{ workspace: 'work', projects: 'all projects' }]);
    expect(machineList.usesOf('other')).toEqual([]);
  });

  it('keep what atm on one says of itself once it answers', async () => {
    api.machineFacts.mockResolvedValueOnce(null);
    await machineList.ask('box');
    expect(machineList.facts).toEqual({});
    const facts = { version: '0.50.0', os: 'linux', arch: 'x86_64' };
    api.machineFacts.mockResolvedValueOnce(facts);
    await machineList.ask('box');
    expect(machineList.facts).toEqual({ box: facts });
    expect(api.machineFacts).toHaveBeenCalledWith('box');
  });
});

describe('renaming', () => {
  it('renames it, trimmed, and reads the list again', async () => {
    api.renameMachine.mockResolvedValueOnce({ ok: true });
    api.machinesInUse.mockResolvedValueOnce({ machines: [{ ...box, name: 'Builder' }], uses });
    expect(await machineList.rename('box', '  Builder ')).toBe(true);
    expect(api.renameMachine).toHaveBeenCalledWith('box', 'Builder');
    expect(machineList.of('box')?.name).toBe('Builder');
    expect(machineList.problem).toBeNull();
  });

  it('says why not', async () => {
    api.renameMachine.mockResolvedValueOnce({ ok: false, message: 'a name can’t be empty' });
    expect(await machineList.rename('box', ' ')).toBe(false);
    expect(machineList.problem).toBe('a name can’t be empty');
  });
});

describe('removing', () => {
  it('removes it at once, saying which workspaces listed it, and reads the list again', async () => {
    api.removeMachine.mockResolvedValueOnce({ ok: true, workspaces: ['work'] });
    api.machinesInUse.mockResolvedValueOnce({ machines: [], uses: [] });
    expect(await machineList.remove('box')).toEqual(['work']);
    expect(api.removeMachine).toHaveBeenCalledWith('box');
    expect(machineList.machines).toEqual([]);
    expect(machineList.usesOf('box')).toEqual([]);
  });

  it('says why not, and removes nothing', async () => {
    api.removeMachine.mockResolvedValueOnce({ ok: false, message: 'no machine box' });
    expect(await machineList.remove('box')).toBeNull();
    expect(machineList.problem).toBe('no machine box');
    expect(machineList.machines).toEqual([box]);
  });
});
