import { describe, expect, it } from 'vitest';
import type { RemoteProject } from '../../src/lib/load';
import { onMachine, remoteEntries, remoteSources, sourceKey, type RemoteSource } from '../../src/lib/remote-projects';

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
