import { describe, expect, it, vi } from 'vitest';
import { REVIEW_STATUS, tabCard, taskStatus, type CardSources } from '../../src/lib/tab-cards';

// What a sidebar tab shows as a card (lib/tab-cards.ts, ATM-1110): the title of what its address shows, and a task's
// or a review's status, from what the page has of the project; nothing for a page with no title of its own
const sources = (): CardSources => ({
  task: vi.fn((project: string, ref: string) =>
    project === 'a' && ref === 'ALP-3' ? { name: 'Sign in', kind: 'active' as const, label: 'In Progress' } : null,
  ),
  review: vi.fn((project: string, ref: string) =>
    project === 'a' && ref === 'CR-7' ? { title: 'The new sign-in', status: 'changes_requested' as const } : null,
  ),
  document: vi.fn((project: string, path: string) =>
    project === 'a' && path === 'docs/sign-in.md' ? 'Signing in' : null,
  ),
});

describe('tabCard', () => {
  it('a task’s page: its name, and its status by its kind, in its kind’s color', () => {
    const s = sources();
    expect(tabCard('/projects/a/tasks/ALP-3', s)).toEqual({
      title: 'Sign in',
      status: { icon: 'play', color: 'var(--accent)', label: 'In Progress' },
    });
    expect(s.task).toHaveBeenCalledWith('a', 'ALP-3');
  });

  it('a task whose status has no kind the page knows: its name, no status', () => {
    const s = { ...sources(), task: () => ({ name: 'Sign in', kind: undefined, label: 'Odd' }) };
    expect(tabCard('/projects/a/tasks/ALP-3', s)).toEqual({ title: 'Sign in', status: null });
  });

  it('a review’s page, any of its sections: its title and status', () => {
    const card = { title: 'The new sign-in', status: REVIEW_STATUS.changes_requested };
    expect(tabCard('/projects/a/reviews/CR-7', sources())).toEqual(card);
    expect(tabCard('/projects/a/reviews/CR-7/diffs', sources())).toEqual(card);
  });

  it.each([
    ['its own page', '/projects/a/documents/docs/sign-in.md'],
    ['open over a page', '/projects/a/kanban?doc=docs/sign-in.md'],
    ['at lines', '/projects/a/kanban?doc=docs/sign-in.md:L4-L9'],
    ['at a heading', '/projects/a/documents/docs/sign-in.md#routes'],
  ])('a document, %s: its title, no status', (_, address) => {
    expect(tabCard(address, sources())).toEqual({ title: 'Signing in', status: null });
  });

  it('a document open over a review’s page names the document, as the tab’s title does', () => {
    expect(tabCard('/projects/a/reviews/CR-7?doc=docs/sign-in.md', sources())).toEqual({
      title: 'Signing in',
      status: null,
    });
  });

  it.each([
    ['a project’s Tasks', '/projects/a/tasks'],
    ['a project’s Kanban', '/projects/a/kanban'],
    ['a project’s Code Reviews', '/projects/a/reviews'],
    ['a project’s Documents', '/projects/a/documents'],
    ['a task open over the Kanban', '/projects/a/kanban?task=ALP-3'],
    ['All Projects’ Overview', '/projects'],
    ['Settings', '/settings'],
    ['a new tab', '/new'],
  ])('%s: no card', (_, address) => {
    expect(tabCard(address, sources())).toBeNull();
  });

  it.each([
    ['a task', '/projects/a/tasks/ALP-9'],
    ['a review', '/projects/a/reviews/CR-9'],
    ['a document', '/projects/a/documents/docs/other.md'],
    ['another project’s task', '/projects/b/tasks/ALP-3'],
  ])('%s the page hasn’t loaded: no card, until it has', (_, address) => {
    expect(tabCard(address, sources())).toBeNull();
  });
});

describe('the statuses', () => {
  it('a task’s by its kind', () => {
    expect(taskStatus('done', 'Done')).toEqual({ icon: 'circle-check', color: 'var(--green)', label: 'Done' });
    expect(taskStatus('blocked', 'Blocked')).toMatchObject({ icon: 'pause', color: 'var(--red)' });
    expect(taskStatus('review', 'In Review')).toMatchObject({ icon: 'eye', color: 'var(--yellow)' });
    expect(taskStatus('todo', 'To Do').icon).toBe('minus');
    expect(taskStatus('skipped', 'Skipped').icon).toBe('x');
  });

  it('a review’s: open, changes asked, approved, closed, in the review list’s colors', () => {
    expect(REVIEW_STATUS.waiting).toEqual({ icon: 'eye', color: 'var(--accent)', label: 'Open' });
    expect(REVIEW_STATUS.approved.color).toBe('var(--green)');
    expect(REVIEW_STATUS.changes_requested.color).toBe('var(--red)');
    expect(REVIEW_STATUS.closed.color).toBe('var(--text-muted)');
  });
});
