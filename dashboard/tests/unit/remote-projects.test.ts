import { describe, expect, it } from 'vitest';
import type { ConnectionState } from '../../src/lib/api/machines';
import type { RemoteProject } from '../../src/lib/load';
import {
  absentLine,
  absentMachines,
  onMachine,
  presentProjects,
  remoteEntries,
  remoteSources,
  returnedMachines,
  sourceKey,
  type RemoteSource,
} from '../../src/lib/remote-projects';

// ATM-1039: a workspace's remote projects as projects of the page
const entry = (over: Partial<RemoteProject>): RemoteProject => ({
  machine: 'box',
  machineName: 'Build box',
  workspace: 'work',
  all: false,
  id: 'atm',
  name: 'ATM',
  ...over,
});
// The machine's answer's `projects`, as listRemoteProjects gives them
const listed = (...ids: string[]) => ids.map((id) => ({ id, name: id.toUpperCase(), path: `/p/${id}` }));
const source = (over: Partial<RemoteSource> = {}): RemoteSource => ({
  machine: 'box',
  machineName: 'Build box',
  workspace: 'work',
  all: false,
  projects: [{ id: 'atm', name: 'ATM' }],
  ...over,
});

describe('the sources of a workspace’s remote projects', () => {
  it('group its entries by machine and workspace there, in order, each project once', () => {
    expect(
      remoteSources([
        entry({}),
        entry({ id: 'lfb', name: null }),
        entry({ id: 'atm' }),
        entry({ machine: 'mini', machineName: 'Mini', id: 'x' }),
        entry({ workspace: 'home', all: true, id: null, name: null }),
      ]),
    ).toEqual([
      source({
        projects: [
          { id: 'atm', name: 'ATM' },
          { id: 'lfb', name: null },
        ],
      }),
      source({ machine: 'mini', machineName: 'Mini', projects: [{ id: 'x', name: 'ATM' }] }),
      source({ workspace: 'home', all: true, projects: [] }),
    ]);
  });

  it('none from none; a key per machine and workspace', () => {
    expect(remoteSources([])).toEqual([]);
    expect(sourceKey({ machine: 'box', workspace: 'work' })).not.toBe(sourceKey({ machine: 'box', workspace: 'home' }));
  });
});

describe('a source’s page projects', () => {
  it('as the machine lists them: those it names, marked with the machine, no logo', () => {
    expect(onMachine('ATM', 'Build box')).toBe('ATM @ Build box');
    expect(remoteEntries(source(), listed('lfb', 'atm'))).toEqual([
      expect.objectContaining({
        id: 'atm@box',
        name: 'ATM @ Build box',
        path: '/p/atm',
        logo: null,
        missing: false,
        home: { machine: 'box', machineName: 'Build box', workspace: 'work', project: 'atm' },
      }),
    ]);
  });

  it('all of a workspace there: every one it lists', () => {
    expect(remoteEntries(source({ all: true, projects: [] }), listed('a', 'b')).map((e) => e.id)).toEqual([
      'a@box',
      'b@box',
    ]);
  });

  it('one it no longer lists is missing, under the name the workspace gave it (or its ID)', () => {
    const [atm, gone] = remoteEntries(
      source({
        projects: [
          { id: 'atm', name: 'ATM' },
          { id: 'gone', name: null },
        ],
      }),
      listed('atm'),
    );
    expect([atm.missing, gone.missing, gone.name, gone.path]).toEqual([false, true, 'gone @ Build box', '']);
  });

  it('a machine not read: the projects the workspace names, as it named them; all of one waits', () => {
    expect(remoteEntries(source(), null)).toEqual([
      expect.objectContaining({ id: 'atm@box', name: 'ATM @ Build box', missing: false, path: '' }),
    ]);
    expect(remoteEntries(source({ all: true, projects: [] }), null)).toEqual([]);
  });
});

// ATM-1041 (§5.4): a machine that isn't connected leaves its projects out of the views across projects
describe('the machines the views across projects leave out', () => {
  const local = { id: 'p1', name: 'P1', path: '/p1', missing: false, summary: null, worktrees: [] };
  const [atm, lfb] = remoteEntries(
    source({
      projects: [
        { id: 'atm', name: 'ATM' },
        { id: 'lfb', name: 'LFB' },
      ],
    }),
    null,
  );
  const [mini] = remoteEntries(
    source({ machine: 'mini', machineName: 'Mini', projects: [{ id: 'x', name: 'X' }] }),
    null,
  );
  const projects = [local, atm, lfb, mini];
  const states = (told: Record<string, ConnectionState>) => (machine: string) => told[machine];

  it('none while every machine is connected, or not told yet: every project shown', () => {
    const everyone: Record<string, ConnectionState>[] = [
      {},
      { box: { kind: 'connected' }, mini: { kind: 'connected' } },
    ];
    for (const told of everyone) {
      const absent = absentMachines(projects, states(told));
      expect(absent).toEqual([]);
      expect(presentProjects(projects, absent)).toEqual(projects);
    }
  });

  it.each([
    [{ kind: 'reconnecting', retry_in: 10, why: 'lost' }, 'offline'],
    [{ kind: 'offline' }, 'offline'],
    [{ kind: 'connecting' }, 'connecting'],
    [{ kind: 'installing', attempt: 1, sent: 0, total: 9 }, 'connecting'],
    [{ kind: 'awaiting_approval', url: 'https://login.example/a' }, 'connecting'],
    [{ kind: 'endpoint_unavailable' }, 'stopped'],
    [{ kind: 'host_key_changed' }, 'stopped'],
    [{ kind: 'failed', message: 'no' }, 'stopped'],
  ] as [ConnectionState, string][])('%o: its projects left out, %s', (state, why) => {
    const absent = absentMachines(projects, states({ box: state, mini: { kind: 'connected' } }));
    expect(absent).toEqual([{ machine: 'box', machineName: 'Build box', projects: 2, why }]);
    expect(presentProjects(projects, absent).map((p) => p.id)).toEqual(['p1', 'x@mini']);
  });

  it('each machine on its own, in the order their projects come; local projects never', () => {
    const absent = absentMachines(projects, states({ box: { kind: 'offline' }, mini: { kind: 'offline' } }));
    expect(absent.map((a) => [a.machine, a.projects])).toEqual([
      ['box', 2],
      ['mini', 1],
    ]);
    expect(presentProjects(projects, absent)).toEqual([local]);
  });

  it('a machine out before and not now has returned; one still out, or out only now, hasn’t', () => {
    const out = (machine: string) => ({ machine, machineName: machine, projects: 1, why: 'offline' as const });
    expect(returnedMachines([out('box'), out('mini')], [out('mini')])).toEqual(['box']);
    expect(returnedMachines([out('box')], [out('box'), out('mini')])).toEqual([]);
    expect(returnedMachines([], [])).toEqual([]);
  });

  it('say so in a line, one project or more', () => {
    expect(absentLine({ machine: 'box', machineName: 'home-server', projects: 2, why: 'offline' })).toBe(
      'home-server’s 2 projects aren’t shown: offline',
    );
    expect(absentLine({ machine: 'box', machineName: 'Build box', projects: 1, why: 'connecting' })).toBe(
      'Build box’s 1 project isn’t shown: connecting',
    );
    expect(absentLine({ machine: 'box', machineName: 'Build box', projects: 3, why: 'stopped' })).toBe(
      'Build box’s 3 projects aren’t shown: not connected',
    );
  });
});
