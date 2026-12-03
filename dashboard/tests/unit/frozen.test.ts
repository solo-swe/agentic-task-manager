import { describe, expect, it } from 'vitest';
import { leavesFrozen } from '../../src/lib/frozen';

// Frozen tabs (lib/frozen.ts, ATM-890): which steps leave a frozen tab (a new tab, shown) and which change it in place

describe('leavesFrozen', () => {
  const board = '/projects/atm/kanban';

  it.each([
    ['another of the project’s pages', board, '/projects/atm/list'],
    ['its Code Reviews list', board, '/projects/atm/reviews'],
    ['its Inbox', board, '/projects/atm/inbox'],
    ['a filter or search (the query)', board, '/projects/atm/kanban?sprint=Next&q=tabs'],
    ['a task’s details over the page', board, '/projects/atm/kanban?task=ATM-7'],
    ['a document over the page', board, '/projects/atm/kanban?doc=docs/x.md'],
    ['All projects’ other tabs', '/projects', '/board'],
    ['a review’s own sub-tab', '/projects/atm/reviews/CR-7', '/projects/atm/reviews/CR-7/diffs'],
    ['the same address in another workspace’s form', '/w/work/projects/atm/kanban', '/w/work/projects/atm/list'],
  ])('stays in place: %s', (_, from, to) => {
    expect(leavesFrozen(from, to)).toBe(false);
  });

  it.each([
    ['a task’s own page', board, '/projects/atm/tasks/ATM-7'],
    ['a review', board, '/projects/atm/reviews/CR-7'],
    ['another review from a review', '/projects/atm/reviews/CR-7', '/projects/atm/reviews/CR-8'],
    ['a document’s own page', board, '/projects/atm/documents/docs/x.md'],
    ['another project', board, '/projects/other/kanban'],
    ['All projects', board, '/projects'],
    ['a project from All projects', '/projects', board],
    ['New Tab', board, '/new'],
    ['the Workspaces screen', board, '/workspaces'],
    ['another workspace', board, '/w/work/projects/atm/kanban'],
  ])('leaves: %s', (_, from, to) => {
    expect(leavesFrozen(from, to)).toBe(true);
  });
});
