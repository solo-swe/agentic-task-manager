import { describe, expect, it } from 'vitest';
import { EVERY_FEATURE, collectionOf, collectionOfTab, featuresOf } from '../../src/lib/collections';

// The collections as atm serves them with a project's tasks (lib/collections.ts, ATM-1172)
describe('collections', () => {
  it.each([
    ['inbox', 'inbox'],
    ['tasks', 'tasks'],
    [undefined, 'tasks'],
    ['bogus', 'tasks'],
    [3, 'tasks'],
  ])('an answer naming %j is of the %s', (value, collection) => {
    expect(collectionOf(value)).toBe(collection);
  });

  it('the features named, those known; every one when none are named (an older atm)', () => {
    expect(featuresOf(['sprints', 'bogus', 3, 'claims'])).toEqual(['sprints', 'claims']);
    expect(featuresOf([])).toEqual([]);
    expect(featuresOf(undefined)).toEqual([...EVERY_FEATURE]);
    expect(featuresOf('claims')).toEqual([...EVERY_FEATURE]);
  });

  it('the Inbox tab shows the inbox, every other tab the tasks', () => {
    expect(collectionOfTab('inbox')).toBe('inbox');
    for (const tab of ['kanban', 'list', 'graph', 'project', 'reviews'] as const)
      expect(collectionOfTab(tab)).toBe('tasks');
  });
});
