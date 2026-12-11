import { describe, expect, it } from 'vitest';
import { leavesFrozen, leavesRow } from '../../src/lib/frozen';

// Frozen tabs (lib/frozen.ts, ATM-890, CR-269): which steps leave a frozen tab (a new tab, shown) and which change it in
// place. A frozen tab is its page: its scope, its item and the item's own page

describe('leavesFrozen', () => {
  const board = '/projects/atm/kanban';

  it.each([
    ['another of the Tasks views (List)', board, '/projects/atm/list'],
    ['the Dependencies view', board, '/projects/atm/graph'],
    ['Analysis’s other view (Progress to Agents)', '/projects/atm/progress', '/projects/atm/agents'],
    ['a filter or search (the query)', board, '/projects/atm/kanban?sprint=Next&q=tabs'],
    ['a task’s details over the page', board, '/projects/atm/kanban?task=ATM-7'],
    ['a document over the page', board, '/projects/atm/kanban?doc=docs/x.md'],
    ['All projects’ Board to its List', '/board', '/list'],
    ['a review’s own sub-tab', '/projects/atm/reviews/CR-7', '/projects/atm/reviews/CR-7/diffs'],
    ['the Code Reviews list’s filter', '/projects/atm/reviews', '/projects/atm/reviews?status=waiting'],
    ['the same steps in another workspace’s form', '/w/work/projects/atm/kanban', '/w/work/projects/atm/list'],
    ['the same address (a link to the page shown)', board, board],
  ])('stays in place: %s', (_, from, to) => {
    expect(leavesFrozen(from, to)).toBe(false);
  });

  it.each([
    ['the Progress tab (the Progress popup’s link, CR-269)', board, '/projects/atm/progress?sprint=s1'],
    ['its Inbox', board, '/projects/atm/inbox'],
    ['its Code Reviews list', board, '/projects/atm/reviews'],
    ['its Overview', board, '/projects/atm/project'],
    ['a sprint’s board from the Timeline', '/projects/atm/timeline', '/projects/atm/kanban?sprint=s1'],
    ['a task’s own page', board, '/projects/atm/tasks/ATM-7'],
    ['a review', board, '/projects/atm/reviews/CR-7'],
    ['a review from the Code Reviews list', '/projects/atm/reviews', '/projects/atm/reviews/CR-7'],
    ['another review from a review', '/projects/atm/reviews/CR-7', '/projects/atm/reviews/CR-8'],
    ['the list from a review', '/projects/atm/reviews/CR-7', '/projects/atm/reviews'],
    ['a document’s own page', board, '/projects/atm/documents/docs/x.md'],
    ['another project', board, '/projects/other/kanban'],
    ['All projects', board, '/projects'],
    ['a project from All projects', '/projects', board],
    ['All projects’ cards to its Board', '/projects', '/board'],
    ['New Tab', board, '/new'],
    ['the Workspaces screen', board, '/workspaces'],
    ['another workspace', board, '/w/work/projects/atm/kanban'],
  ])('leaves: %s', (_, from, to) => {
    expect(leavesFrozen(from, to)).toBe(true);
  });
});

// A Projects row (ATM-904, docs/ui-simplification-design.md §3.2): its project's tabs are its own; another scope or an
// item's own page opens a new tab
describe('leavesRow', () => {
  const board = '/projects/atm/kanban';

  it.each([
    ['another of its tabs (the Tasks views)', board, '/projects/atm/list'],
    ['its Inbox', board, '/projects/atm/inbox'],
    ['its Code Reviews list', board, '/projects/atm/reviews'],
    ['its Overview', board, '/projects/atm/project'],
    ['a sprint’s board from the Timeline', '/projects/atm/timeline', '/projects/atm/kanban?sprint=s1'],
    ['a filter or search (the query)', board, '/projects/atm/kanban?sprint=Next&q=tabs'],
    ['a task’s details over the page', board, '/projects/atm/kanban?task=ATM-7'],
    ['a document over the page', board, '/projects/atm/kanban?doc=docs/x.md'],
    ['its project with no tab named (the row’s start)', '/projects/atm', board],
    ['All Projects’ cards to its Board', '/projects', '/board'],
    ['the same steps in another workspace’s form', '/w/work/projects/atm/kanban', '/w/work/projects/atm/list'],
    ['back from an item’s page to a tab', '/projects/atm/reviews/CR-7', '/projects/atm/reviews'],
    ['a review’s own sub-tab', '/projects/atm/reviews/CR-7', '/projects/atm/reviews/CR-7/diffs'],
  ])('stays in the row: %s', (_, from, to) => {
    expect(leavesRow(from, to)).toBe(false);
  });

  it.each([
    ['a task’s own page', board, '/projects/atm/tasks/ATM-7'],
    ['a review', board, '/projects/atm/reviews/CR-7'],
    ['a review from the Code Reviews list', '/projects/atm/reviews', '/projects/atm/reviews/CR-7'],
    ['another review from a review', '/projects/atm/reviews/CR-7', '/projects/atm/reviews/CR-8'],
    ['a document’s own page', board, '/projects/atm/documents/docs/x.md'],
    ['another project', board, '/projects/other/kanban'],
    ['All Projects', board, '/projects'],
    ['a project from All Projects', '/projects', board],
    ['New Tab', board, '/new'],
    ['the Workspaces screen', board, '/workspaces'],
    ['another workspace', board, '/w/work/projects/atm/kanban'],
  ])('opens a new tab: %s', (_, from, to) => {
    expect(leavesRow(from, to)).toBe(true);
  });
});
