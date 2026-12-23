import { describe, expect, it } from 'vitest';
import type { LinkState, Machine, RemoteListEntry } from '$generated/api';
import {
  machineAddress,
  machineLine,
  machineName,
  machineUses,
  platformName,
  stateWord,
} from '../../src/lib/machine-uses';

// ATM-1042: what the Workspaces screen says of a machine
const entry = (machine: string, extra: Partial<RemoteListEntry>): RemoteListEntry => ({
  machine,
  machine_name: machine,
  workspace: 'default',
  all: false,
  id: null,
  name: null,
  ...extra,
});

describe('the workspaces using a machine', () => {
  it('are those listing its projects, in their order, each with which', () => {
    const uses = [
      {
        workspace: 'work',
        entries: [
          entry('box', { id: 'atm', name: 'ATM' }),
          entry('other', { id: 'x', name: 'X' }),
          entry('box', { id: 'lab', name: 'LAB' }),
        ],
      },
      { workspace: 'home', entries: [entry('box', { all: true })] },
      { workspace: 'play', entries: [entry('box', { all: true, workspace: 'games' })] },
      { workspace: 'none', entries: [entry('other', { all: true })] },
    ];
    expect(machineUses(uses, 'box')).toEqual([
      { workspace: 'work', projects: 'ATM, LAB' },
      { workspace: 'home', projects: 'all projects' },
      { workspace: 'play', projects: 'all projects of games' },
    ]);
    expect(machineUses(uses, 'other')).toEqual([
      { workspace: 'work', projects: 'X' },
      { workspace: 'none', projects: 'all projects' },
    ]);
  });

  it('name a project by its ID without a name, and once when listed twice', () => {
    const uses = [
      { workspace: 'w', entries: [entry('box', { id: 'atm' }), entry('box', { id: 'atm' }), entry('box', {})] },
    ];
    expect(machineUses(uses, 'box')).toEqual([{ workspace: 'w', projects: 'atm, a project' }]);
  });

  it.each([
    ['no uses', []],
    ['a workspace without entries', [{ workspace: 'w', entries: [] }]],
  ])('are none for %s', (_, uses) => {
    expect(machineUses(uses, 'box')).toEqual([]);
  });
});

describe('a machine’s detail line', () => {
  const machine: Machine = { id: 'box', name: 'Build box', host: 'build-box.lan', route: 'ssh' };

  it('calls it by its name, else its ID, as atm does', () => {
    expect(machineName(machine)).toBe('Build box');
    expect(machineName({ id: 'box', host: 'box.lan' })).toBe('box');
  });

  it('says how it is reached, a user and a port only when given', () => {
    expect(machineAddress(machine)).toBe('build-box.lan');
    expect(machineAddress({ ...machine, user: 'me' })).toBe('me@build-box.lan');
    expect(machineAddress({ ...machine, user: 'me', port: 2222 })).toBe('me@build-box.lan:2222');
    expect(machineAddress({ ...machine, port: 2222 })).toBe('build-box.lan:2222');
  });

  it('adds what atm there says once it has said it', () => {
    expect(machineLine(machine, null)).toBe('SSH · build-box.lan');
    expect(machineLine({ ...machine, route: undefined }, null)).toBe('SSH · build-box.lan');
    const facts = { version: '0.48.0', os: 'linux', arch: 'aarch64', api: '1.0' };
    expect(machineLine({ ...machine, user: 'me' }, facts)).toBe('SSH · me@build-box.lan · atm 0.48.0 · Linux arm64');
    const older = { version: '0.47.0', os: null, arch: null, api: null };
    expect(machineLine(machine, older)).toBe('SSH · build-box.lan · atm 0.47.0');
  });

  it.each([
    [{ os: 'linux', arch: 'x86_64' }, 'Linux x64'],
    [{ os: 'macos', arch: 'aarch64' }, 'macOS arm64'],
    [{ os: 'windows', arch: 'x86_64' }, 'Windows x64'],
    [{ os: 'freebsd', arch: 'riscv64' }, 'freebsd riscv64'],
    [{ os: 'linux', arch: null }, 'Linux'],
    [{ os: null, arch: 'x86_64' }, null],
  ])('names the platform %o %s', (platform, named) => {
    expect(platformName({ version: '1', api: null, ...platform })).toBe(named);
  });

  it('names no platform without facts', () => {
    expect(platformName(null)).toBeNull();
  });
});

describe('a machine’s state in a word or two', () => {
  it.each<[LinkState | undefined, string]>([
    [undefined, 'not connected'],
    [{ kind: 'connected' }, 'connected'],
    [{ kind: 'connecting' }, 'connecting'],
    [{ kind: 'installing', attempt: 1, sent: 0, total: 0 }, 'installing atm'],
    [{ kind: 'awaiting_approval', url: 'https://login' }, 'waiting for approval'],
    [{ kind: 'reconnecting', retry_in: 30, why: 'lost' }, 'reconnecting'],
    [{ kind: 'offline' }, 'offline'],
    [{ kind: 'endpoint_unavailable' }, 'atm not running'],
    [{ kind: 'version_mismatch', update: 'machine', here: 3, there: 2 }, 'versions differ'],
    [{ kind: 'host_key_unknown', fingerprint: 'SHA256:x' }, 'host key to confirm'],
    [{ kind: 'host_key_changed' }, 'host key changed'],
    [{ kind: 'auth_failed', reason: 'no key' }, 'sign-in failed'],
    [{ kind: 'unsupported_platform', os: 'plan9', arch: 'mips' }, 'platform not supported'],
    [{ kind: 'install_failed', reason: 'disk full' }, 'install failed'],
    [{ kind: 'failed', message: 'no' }, 'failed'],
  ])('%o is %s', (state, word) => {
    expect(stateWord(state)).toBe(word);
  });

  it('a newer app’s state is its kind', () => {
    expect(stateWord({ kind: 'dreaming' } as unknown as LinkState)).toBe('dreaming');
  });
});
