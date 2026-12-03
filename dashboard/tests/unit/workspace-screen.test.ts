import { describe, expect, it } from 'vitest';
import type { AppTab } from '../../src/lib/app-tabs.svelte';
import type { WorkspaceEntry } from '../../src/lib/load';
import {
  closingTabs,
  draftProblem,
  dropOrder,
  firstUnusedColor,
  knownElsewhere,
  stepOrder,
  workspaceId,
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
});
