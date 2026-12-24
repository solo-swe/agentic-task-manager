import { describe, expect, it } from 'vitest';
import {
  groupedDrop,
  groupedOrder,
  groupedTitle,
  knownProjectName,
  knownTabLayout,
  knownTabLayouts,
  knownTabSize,
  rowLabel,
  tabGroups,
  tabNaming,
} from '../../src/lib/sidebar-look';

describe('what is kept (ATM-1091)', () => {
  it.each([
    ['key', 'key'],
    ['name', 'name'],
    ['both', 'both'],
    ['Key', 'both'],
    ['', 'both'],
    [3, 'both'],
    [null, 'both'],
  ] as const)('a project’s name %j reads as %s', (value, shown) => {
    expect(knownProjectName(value)).toBe(shown);
  });

  it.each([
    ['titled', 'titled'],
    ['grouped', 'grouped'],
    ['by-project', 'titled'],
    [undefined, 'titled'],
  ] as const)('a tab layout %j reads as %s', (value, layout) => {
    expect(knownTabLayout(value)).toBe(layout);
  });

  it.each([
    ['nothing stored: titled, both', undefined, undefined, { pinned: 'titled', open: 'titled' }],
    ['the one layout of before: both', {}, 'grouped', { pinned: 'grouped', open: 'grouped' }],
    ['each its own', { pinned: 'grouped', open: 'titled' }, 'titled', { pinned: 'grouped', open: 'titled' }],
    ['one set: the other the one of before', { open: 'titled' }, 'grouped', { pinned: 'grouped', open: 'titled' }],
    ['an unknown one: the one of before', { pinned: 'stacked' }, 'grouped', { pinned: 'grouped', open: 'grouped' }],
    ['not an object: the one of before', 'grouped', 'titled', { pinned: 'titled', open: 'titled' }],
    ['null: the one of before', null, 'grouped', { pinned: 'grouped', open: 'grouped' }],
  ] as const)('sections’ layouts, %s (ATM-1151)', (_case, stored, shared, layouts) => {
    expect(knownTabLayouts(stored, shared)).toEqual(layouts);
  });

  it.each([
    ['minimal', 'minimal'],
    ['card', 'card'],
    ['Card', 'minimal'],
    ['large', 'minimal'],
    [2, 'minimal'],
    [undefined, 'minimal'],
  ] as const)('a tab size %j reads as %s (ATM-1110)', (value, size) => {
    expect(knownTabSize(value)).toBe(size);
  });
});

describe('a project’s name in a row or header (ATM-1091)', () => {
  it.each([
    ['ATM', 'Agentic Task Manager', 'both', 'ATM · Agentic Task Manager'],
    ['ATM', 'Agentic Task Manager', 'key', 'ATM'],
    ['ATM', 'Agentic Task Manager', 'name', 'Agentic Task Manager'],
    [null, 'Agentic Task Manager', 'key', 'Agentic Task Manager'],
    [undefined, 'Agentic Task Manager', 'both', 'Agentic Task Manager'],
    ['  ', 'Agentic Task Manager', 'key', 'Agentic Task Manager'],
    ['atm', 'atm', 'both', 'atm'],
  ] as const)('%j %j, %s → %j', (key, name, shown, label) => {
    expect(rowLabel(key, name, shown)).toBe(label);
  });

  it('a tab names its project by its key unless the name is asked for: it has little room', () => {
    const atm = { key: 'ATM', name: 'Agentic Task Manager' };
    expect(tabNaming(atm, 'key')).toEqual(atm);
    expect(tabNaming(atm, 'both')).toEqual(atm);
    expect(tabNaming(atm, 'name')).toEqual({ key: null, name: 'Agentic Task Manager' });
    expect(tabNaming(undefined, 'name')).toBeUndefined();
  });
});

describe('tabs grouped by project (ATM-1091)', () => {
  const projectOf = (tab: string) => (tab.startsWith('-') ? null : tab.split(':')[0]);

  it('groups in the order their first tab comes, each group’s tabs in theirs; none for no tabs', () => {
    const tabs = ['a:1', 'b:1', '-:1', 'a:2', 'b:2', '-:2'];
    expect(tabGroups(tabs, projectOf)).toEqual([
      { project: 'a', tabs: ['a:1', 'a:2'] },
      { project: 'b', tabs: ['b:1', 'b:2'] },
      { project: null, tabs: ['-:1', '-:2'] },
    ]);
    expect(groupedOrder(tabs, projectOf)).toEqual(['a:1', 'a:2', 'b:1', 'b:2', '-:1', '-:2']);
    expect(tabGroups([], projectOf)).toEqual([]);
  });

  it.each([
    ['ATM - Tasks', 'ATM', 'Tasks'],
    ['ATM - CR-134', 'ATM', 'CR-134'],
    ['ATM-12', 'ATM', 'ATM-12'],
    ['All - Overview', 'ATM', 'All - Overview'],
    ['Agentic Task M… - Tasks', 'Agentic Task M…', 'Tasks'],
  ])('%j under %j’s header reads %j', (title, scope, shown) => {
    expect(groupedTitle(title, scope)).toBe(shown);
  });

  describe('a tab dropped', () => {
    const tabs = ['a:1', 'b:1', 'a:2', 'c:1'];
    const shown = groupedOrder(tabs, projectOf);
    const drop = (id: string, at: number, list = tabs) =>
      groupedDrop(list, groupedOrder(list, projectOf), id, at, projectOf);

    it('within its group: before the tab it lands above, as an index among the others', () => {
      expect(shown).toEqual(['a:1', 'a:2', 'b:1', 'c:1']);
      expect(drop('a:2', 0)).toBe(0);
      expect(drop('a:1', 2)).toBe(2);
    });

    it('inside another project’s group, or out of its own when the section has one: nowhere', () => {
      expect(drop('a:1', 3)).toBeNull();
      expect(drop('a:1', 4)).toBeNull();
      const two = ['b:1', 'b:2', 'a:1', 'c:1'];
      expect(drop('a:1', 1, two)).toBeNull();
      expect(drop('a:1', 1)).toBe(1);
    });

    it('from the other section: into its project’s group there, or between groups when there is none', () => {
      expect(drop('a:9', 1)).toBe(tabs.indexOf('a:2'));
      expect(drop('a:9', 2)).toBe(tabs.indexOf('a:2') + 1);
      expect(drop('a:9', 3)).toBeNull();
      expect(drop('d:1', 3)).toBe(tabs.indexOf('c:1'));
      expect(drop('d:1', 4)).toBe(tabs.length);
      expect(drop('d:1', 0)).toBe(0);
      expect(drop('d:1', 1)).toBeNull();
    });

    it('into an empty section: its start', () => {
      expect(groupedDrop([], [], 'a:1', 0, projectOf)).toBe(0);
    });

    it('a tab of no project moves among the tabs of none', () => {
      const mixed = ['a:1', '-:1', '-:2'];
      expect(drop('-:2', 1, mixed)).toBe(1);
      expect(drop('-:2', 0, mixed)).toBeNull();
    });
  });
});
