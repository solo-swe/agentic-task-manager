import { describe, expect, it } from 'vitest';
import { ITEMS } from '../../src/lib/address';
import { itemAddress, itemsOf, scopeFromPref } from '../../src/lib/sidebar';

// The app's sidebar: its scope and items (lib/sidebar.ts, ATM-753, docs/sidebar-overhaul-design.md §2)

describe('itemsOf', () => {
  it('a project has seven items, All projects five (no Inbox or Documents)', () => {
    expect(itemsOf('atm')).toEqual(ITEMS);
    expect(itemsOf(null)).toEqual(['overview', 'tasks', 'timeline', 'reviews', 'analysis']);
  });
});

describe('itemAddress', () => {
  it.each([
    ['atm', 'overview', '/projects/atm/project'],
    ['atm', 'inbox', '/projects/atm/inbox'],
    ['atm', 'tasks', '/projects/atm/kanban'],
    ['atm', 'timeline', '/projects/atm/timeline'],
    ['atm', 'reviews', '/projects/atm/reviews'],
    ['atm', 'documents', '/projects/atm/documents'],
    ['atm', 'analysis', '/projects/atm/progress'],
    [null, 'overview', '/projects'],
    [null, 'tasks', '/board'],
    [null, 'timeline', '/timeline'],
    [null, 'reviews', '/reviews'],
    [null, 'analysis', '/progress'],
  ] as const)('%s’s %s opens on its first view: %s', (scope, item, address) => {
    expect(itemAddress('default', scope, item)).toBe(address);
  });

  it('in another workspace, under it; a project’s id is encoded', () => {
    expect(itemAddress('work', 'atm', 'tasks')).toBe('/w/work/projects/atm/kanban');
    expect(itemAddress('work', null, 'overview')).toBe('/w/work/projects');
    expect(itemAddress('', 'a b', 'reviews')).toBe('/projects/a%20b/reviews');
  });

  it('All projects has no Inbox or Documents', () => {
    expect(itemAddress('default', null, 'inbox')).toBeNull();
    expect(itemAddress('default', null, 'documents')).toBeNull();
  });
});

describe('the scope in the preferences', () => {
  const projects = [{ id: 'atm' }, { id: 'gone', missing: true }];

  it('a project by its id, All as an empty string; a project no longer listed or missing is All', () => {
    expect(scopeFromPref('atm', projects)).toBe('atm');
    expect(scopeFromPref('', projects)).toBeNull();
    expect(scopeFromPref('gone', projects)).toBeNull();
    expect(scopeFromPref('other', projects)).toBeNull();
  });
});
