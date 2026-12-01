import { describe, expect, it } from 'vitest';
import type { AppTab } from '../../src/lib/app-tabs.svelte';
import type { ProjectEntry } from '../../src/lib/load';
import { tabBadge, tabSections } from '../../src/lib/tab-rows';
import { summary } from './summary.helpers';

const project = (id: string, codeReviews: number, inbox: number, waiting: string[] = []): ProjectEntry => ({
  id,
  name: id,
  path: `/work/${id}`,
  missing: false,
  summary: {
    ...summary({ needs_you: { review: 0, blocked_on_user: 0, together: 0, code_reviews: codeReviews } }),
    inbox: { open: inbox, questions: 0 },
    needs_you_reviews: waiting.map((reference) => ({ reference, title: reference, why: 'decision' })),
  } as unknown as ProjectEntry['summary'],
});

describe('a tab row’s badge (ATM-807)', () => {
  const projects = [project('a', 2, 3, ['CR-7']), project('b', 1, 0)];

  it.each([
    ['/projects/a/inbox', 3, 'the inbox’s items'],
    ['/projects/a/reviews', 2, 'the reviews waiting on you'],
    ['/projects/a/reviews/CR-7', 1, 'a review waiting on you'],
    ['/projects/a/reviews/CR-8', 0, 'a review not waiting on you'],
    ['/reviews', 3, 'All projects’ reviews: summed'],
    ['/projects/a/kanban', 0, 'a page with no badge'],
    ['/projects/b/inbox', 0, 'an empty inbox'],
    ['/projects/gone/inbox', 0, 'a project not listed'],
    ['/projects', 0, 'All projects’ Overview'],
    ['/new', 0, 'the new tab'],
  ])('%s: %i (%s)', (address, count) => {
    expect(tabBadge(address, projects)).toBe(count);
  });

  it('none without a summary', () => {
    expect(tabBadge('/projects/a/inbox', [{ id: 'a', name: 'a', path: '', missing: false, summary: null }])).toBe(0);
  });
});

describe('the sidebar’s sections (ATM-807)', () => {
  it('the pinned tabs, then the open ones, each in order; none, one or many', () => {
    const tab = (id: string, pinned = false): AppTab => ({
      id,
      address: `/${id}`,
      history: { entries: [], at: 0 },
      ...(pinned ? { pinned } : {}),
    });
    expect(tabSections([])).toEqual({ pinned: [], open: [] });
    const [a, b, c] = [tab('a', true), tab('b'), tab('c', true)];
    expect(tabSections([a, b, c])).toEqual({ pinned: [a, c], open: [b] });
  });
});
