// Each project's own tab (ATM-1074): kept per project, read only when the user's view still shows it, written into the
// address that opens the project.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { onOwnTab, rememberedTab, rememberTab } from '../../src/lib/project-tabs';
import type { ViewId } from '../../src/lib/tabs';

// The prefs are another module's (prefs.ts): a stand-in keeps them, as they are written
const prefs = vi.hoisted(() => ({ kept: {} as Record<string, unknown>, writes: 0 }));
vi.mock('../../src/lib/prefs', () => ({
  getPref: (key: string, fallback: unknown) => (key in prefs.kept ? prefs.kept[key] : fallback),
  setPref: (key: string, value: unknown) => {
    prefs.kept[key] = value;
    prefs.writes++;
  },
}));
beforeEach(() => {
  prefs.kept = {};
  prefs.writes = 0;
});

const SHOWN: ViewId[] = ['list', 'kanban', 'graph', 'inbox'];

describe('rememberTab and rememberedTab', () => {
  it('a project never shown has no tab of its own', () => {
    expect(rememberedTab('p1', SHOWN)).toBeNull();
  });

  it('remembers each project apart', () => {
    rememberTab('p1', 'kanban');
    rememberTab('p2', 'inbox');
    expect(rememberedTab('p1', SHOWN)).toBe('kanban');
    expect(rememberedTab('p2', SHOWN)).toBe('inbox');
    expect(rememberedTab('p3', SHOWN)).toBeNull();
  });

  it('a remote project, by its page ID (`<id>@<machine>`), is kept apart from a local one of the same ID, and from its copy on another machine', () => {
    rememberTab('p1', 'kanban');
    rememberTab('p1@laptop', 'inbox');
    rememberTab('p1@server', 'graph');
    expect(rememberedTab('p1', SHOWN)).toBe('kanban');
    expect(rememberedTab('p1@laptop', SHOWN)).toBe('inbox');
    expect(rememberedTab('p1@server', SHOWN)).toBe('graph');
  });

  it('the last tab shown wins', () => {
    rememberTab('p1', 'kanban');
    rememberTab('p1', 'graph');
    expect(rememberedTab('p1', SHOWN)).toBe('graph');
  });

  it('writes nothing when the tab is the one kept already', () => {
    rememberTab('p1', 'kanban');
    rememberTab('p1', 'kanban');
    expect(prefs.writes).toBe(1);
  });

  it('a tab the user view hides now is not opened', () => {
    rememberTab('p1', 'graph');
    expect(rememberedTab('p1', ['list', 'kanban'])).toBeNull();
  });

  it.each([
    ['a tab atm no longer has', { p1: 'timeline' }],
    ['a value that is not a tab', { p1: 7 }],
    ['a list in place of the projects', ['kanban']],
    ['null', null],
  ])('reads %s as none', (_, stored) => {
    prefs.kept.projectTabs = stored;
    expect(rememberedTab('p1', SHOWN)).toBeNull();
  });

  it('keeps writing over a stored value that was junk', () => {
    prefs.kept.projectTabs = ['kanban'];
    rememberTab('p1', 'inbox');
    expect(prefs.kept.projectTabs).toEqual({ p1: 'inbox' });
  });
});

describe('onOwnTab', () => {
  it('opens a project on the tab it was last on', () => {
    rememberTab('p2', 'inbox');
    expect(onOwnTab('/projects/p2/kanban', 'p2', SHOWN)).toBe('/projects/p2/inbox');
  });

  it('a project never shown opens on no tab named, so its first, not the tab carried over', () => {
    expect(onOwnTab('/projects/p2/kanban', 'p2', SHOWN)).toBe('/projects/p2');
  });

  it('keeps what else the address holds', () => {
    rememberTab('p2', 'list');
    expect(onOwnTab('/projects/p2/kanban?task=ATM-1', 'p2', SHOWN)).toBe('/projects/p2/list?task=ATM-1');
  });
});
