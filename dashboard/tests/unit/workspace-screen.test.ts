import { describe, expect, it } from 'vitest';
import type { RemoteHome } from '../../src/lib/api/remote';
import type { AppTab } from '../../src/lib/app-tabs.svelte';
import type { RemoteProject, WorkspaceEntry } from '../../src/lib/load';
import {
  byMachine,
  closingTabs,
  draftProblem,
  dropOrder,
  entryAsked,
  firstUnusedColor,
  knownElsewhere,
  remoteClosingTabs,
  remoteEntryLabel,
  stepOrder,
  workspaceId,
  type MachineEntry,
} from '../../src/lib/workspace-screen';

// The Workspaces screen's rules (ATM-844, docs/workspaces-sidebar-design.md §5.1)
describe('the Workspaces screen', () => {
  it.each([
    ['Work', 'work'],
    ['Side projects', 'side-projects'],
    ['  Home  ', 'home'],
    ['Café & Co.', 'cafe-co.'],
    ['v1.2_beta', 'v1.2_beta'],
    ['..hidden', 'hidden'],
    ['💼 Work', 'work'],
    ['💼', ''],
    ['x'.repeat(80), 'x'.repeat(64)],
  ])('%s is the workspace %s', (name, id) => {
    expect(workspaceId(name)).toBe(id);
  });

  const listed: WorkspaceEntry[] = [
    { id: 'default', projects: 1 },
    { id: 'work', projects: 2, name: 'Office', color: 'green' },
  ];
  it.each([
    ['', 'A workspace needs a name.'],
    ['   ', 'A workspace needs a name.'],
    ['💼', 'A name needs letters or digits.'],
    ['Work', 'There is a workspace called Work already.'],
    ['office', 'There is a workspace called office already.'],
    ['Default', 'There is a workspace called Default already.'],
    ['Home', null],
  ])('a draft named %j: %s', (name, problem) => {
    expect(draftProblem(name, listed)).toBe(problem);
  });

  it('suggests the first color no workspace has, else the first', () => {
    expect(firstUnusedColor(listed)).toBe('blue');
    expect(firstUnusedColor([])).toBe('green');
    const all = ['green', 'blue', 'purple', 'orange', 'pink', 'cyan', 'yellow', 'red'].map((color) => ({
      id: color,
      projects: 0,
      color,
    }));
    expect(firstUnusedColor(all)).toBe('green');
  });

  const ids = ['default', 'work', 'home', 'lab'];
  it.each([
    // Up: before the one dropped on
    ['home', 'default', { before: 'default' }],
    ['lab', 'work', { before: 'work' }],
    // Down: after it
    ['default', 'work', { before: 'home' }],
    ['work', 'lab', { before: null }],
    // On itself, or one not listed: nothing
    ['work', 'work', null],
    ['nope', 'work', null],
  ])('%s dropped on %s goes %o', (dragged, target, order) => {
    expect(dropOrder(ids, dragged, target)).toEqual(order);
  });

  it.each([
    ['work', -1, { before: 'default' }],
    ['work', 1, { before: 'lab' }],
    ['home', 1, { before: null }],
    ['default', -1, null],
    ['lab', 1, null],
  ] as const)('%s a step of %i goes %o', (id, step, order) => {
    expect(stepOrder(ids, id, step)).toEqual(order);
  });

  it('offers the projects other workspaces list, each once, by name; not those here or missing', () => {
    const member = (id: string, name: string, path: string, missing = false) => ({ id, name, path, missing });
    const members = new Map([
      ['default', [member('a', 'Alpha', '/a'), member('b', 'Beta', '/b'), member('g', 'Gone', '/g', true)]],
      ['work', [member('a', 'Alpha', '/a')]],
      ['lab', [member('b2', 'Beta', '/b'), member('c', 'Charlie', '/c')]],
    ]);
    expect(knownElsewhere(members, ['default', 'work', 'lab'], 'work')).toEqual([
      { id: 'b', name: 'Beta', path: '/b', workspace: 'default' },
      { id: 'c', name: 'Charlie', path: '/c', workspace: 'lab' },
    ]);
    expect(knownElsewhere(members, ['default', 'work', 'lab'], 'nope').map((p) => p.id)).toEqual(['a', 'b', 'c']);
    expect(knownElsewhere(new Map(), ['default'], 'default')).toEqual([]);
  });

  it('closes a workspace’s tabs, or one project’s there: the open ones, the pinned ones apart', () => {
    const tab = (id: string, address: string, pinned = false): AppTab => ({
      id,
      address,
      history: { entries: [{ address, state: {} }], at: 0 },
      ...(pinned ? { pinned: true } : {}),
    });
    const tabs = [
      tab('t1', '/w/work/projects/a/list'),
      tab('t2', '/w/work/projects/b/list', true),
      tab('t3', '/w/work/projects/a/reviews', true),
      tab('t4', '/projects/a/list'),
      tab('t5', '/w/work/board'),
    ];
    const ids = (found: { open: AppTab[]; pinned: AppTab[] }) => ({
      open: found.open.map((t) => t.id),
      pinned: found.pinned.map((t) => t.id),
    });
    expect(ids(closingTabs(tabs, 'work', 'a'))).toEqual({ open: ['t1'], pinned: ['t3'] });
    expect(ids(closingTabs(tabs, 'work'))).toEqual({ open: ['t1', 't5'], pinned: ['t2', 't3'] });
    expect(ids(closingTabs(tabs, 'default', 'a'))).toEqual({ open: ['t4'], pinned: [] });
    expect(ids(closingTabs(tabs, 'home'))).toEqual({ open: [], pinned: [] });
  });

  // ATM-1053: a workspace's remote entries, after its own projects, by machine
  const entry = (machine: string, over: Partial<RemoteProject> = {}): RemoteProject => ({
    machine,
    machineName: machine === 'box' ? 'Build box' : machine,
    workspace: 'default',
    all: false,
    id: 'atm',
    name: 'ATM',
    ...over,
  });

  it('says what a remote entry is: its name there, else its ID, or all of a workspace’s', () => {
    expect(remoteEntryLabel(entry('box'))).toBe('ATM');
    expect(remoteEntryLabel(entry('box', { name: null }))).toBe('atm');
    expect(remoteEntryLabel(entry('box', { name: null, id: null }))).toBe('A project');
    expect(remoteEntryLabel(entry('box', { all: true, id: null, name: null }))).toBe(
      'All projects of its default workspace',
    );
    expect(remoteEntryLabel(entry('box', { all: true, workspace: 'work', id: null, name: null }))).toBe(
      'All projects of its work workspace',
    );
  });

  it('groups the remote entries by machine, each where its first entry is, in their order', () => {
    expect(byMachine([])).toEqual([]);
    const groups = byMachine([
      entry('box'),
      entry('home', { all: true, id: null, name: null }),
      entry('box', { id: 'lab', name: 'Lab', workspace: 'work' }),
    ]);
    expect(groups).toEqual([
      {
        machine: 'box',
        machineName: 'Build box',
        entries: [
          { key: 'default atm', label: 'ATM', all: false, workspace: 'default', project: 'atm' },
          { key: 'work lab', label: 'Lab', all: false, workspace: 'work', project: 'lab' },
        ],
      },
      {
        machine: 'home',
        machineName: 'home',
        entries: [
          {
            key: 'default *',
            label: 'All projects of its default workspace',
            all: true,
            workspace: 'default',
            project: null,
          },
        ],
      },
    ]);
  });

  // ATM-1107: a remote entry's removal, asked from a project's right-click or its row
  describe('a remote entry removed', () => {
    // box: default's atm, all of default's, work's lab; home: all of default's
    const groups = byMachine([
      entry('box'),
      entry('box', { all: true, id: null, name: null }),
      entry('box', { id: 'lab', name: 'Lab', workspace: 'work' }),
      entry('home', { all: true, id: null, name: null }),
    ]);
    const box = groups[0]!;
    const [atm, allOfDefault, lab] = box.entries as [MachineEntry, MachineEntry, MachineEntry];
    const at = (project: string, workspace = 'default', machine = 'box') => ({ machine, workspace, project });

    it.each([
      ['its own entry', at('atm'), 'default atm'],
      ['all of its workspace’s, without one of its own', at('ci'), 'default *'],
      ['its own in another of the machine’s workspaces', at('lab', 'work'), 'work lab'],
      ['all of the workspace’s on another machine', at('atm', 'default', 'home'), 'default *'],
      ['none, in a workspace not listed', at('lab', 'games'), null],
      ['none, on a machine not listed', at('atm', 'default', 'gone'), null],
    ])('the entry asked for is %s', (_, home, key) => {
      expect(entryAsked(groups, home)?.key ?? null).toBe(key);
    });

    const tab = (id: string, address: string, pinned = false): AppTab => ({
      id,
      address,
      history: { entries: [{ address, state: {} }], at: 0 },
      ...(pinned ? { pinned: true } : {}),
    });
    // Each page project's home, as the page lists them: atm and ci of box's default, lab of its work, and x of home's
    const homes: Record<string, RemoteHome> = {
      'atm@box': { machineName: 'Build box', ...at('atm') },
      'ci@box': { machineName: 'Build box', ...at('ci') },
      'lab@box': { machineName: 'Build box', ...at('lab', 'work') },
      'x@home': { machineName: 'home', ...at('x', 'default', 'home') },
    };
    const tabs = [
      tab('t1', '/w/work/projects/atm@box/list'),
      tab('t2', '/w/work/projects/ci@box/list', true),
      tab('t3', '/w/work/projects/lab@box/list'),
      tab('t4', '/w/work/projects/x@home/list'),
      tab('t5', '/w/work/projects/local/list'),
      tab('t6', '/projects/ci@box/list'),
      tab('t7', '/w/work/board'),
    ];
    const ids = (found: { open: AppTab[]; pinned: AppTab[] }) => ({
      open: found.open.map((t) => t.id),
      pinned: found.pinned.map((t) => t.id),
    });
    const closes = (entry: MachineEntry, group = box) =>
      ids(remoteClosingTabs(tabs, 'work', group, entry, (p) => homes[p]));

    it('closes the tabs of the projects it lists that no other entry lists, in the workspace only', () => {
      expect(closes(lab)).toEqual({ open: ['t3'], pinned: [] });
      expect(closes(allOfDefault), 'atm has its own entry still').toEqual({ open: [], pinned: ['t2'] });
      expect(closes(atm), 'all of default’s still lists it').toEqual({ open: [], pinned: [] });
      const alone = byMachine([entry('box')])[0]!;
      expect(closes(alone.entries[0]!, alone)).toEqual({ open: ['t1'], pinned: [] });
      const home = groups[1]!;
      expect(closes(home.entries[0]!, home)).toEqual({ open: ['t4'], pinned: [] });
    });
  });
});
