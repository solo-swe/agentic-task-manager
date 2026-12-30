import { describe, expect, it } from 'vitest';
import type { ReviewForYou, TaskForYou } from '$generated/api';
import type { ProjectEntry } from '../../src/lib/load';
import {
  chosenCount,
  chosenLines,
  chosenNeeds,
  chosenTotal,
  countedTitle,
  DEFAULT_CHOICE,
  knownChoice,
  NEEDS_YOU_KINDS,
  type NeedsYouChoice,
} from '../../src/lib/needs-you-choice';
import { summary } from './summary.helpers';

const review = (n: number, inSprint: boolean): ReviewForYou =>
  ({
    id: `r${n}`,
    reference: `CR-${n}`,
    title: `Review ${n}`,
    why: 'review',
    in_active_sprint: inSprint,
  }) as ReviewForYou;
const task = (key: string, reason: TaskForYou['reason'], inSprint: boolean): TaskForYou =>
  ({ id: key, key, name: `Task ${key}`, reason, in_active_sprint: inSprint }) as TaskForYou;
const needs = {
  needs_you_reviews: [review(1, true), review(2, false)],
  needs_you_tasks: [
    task('A-1', 'review', true),
    task('A-2', 'blocked', true),
    task('A-3', 'blocked', false),
    task('A-4', 'together', true),
    task('A-5', 'together', false),
  ],
};
const project = (id: string, missing = false): ProjectEntry => ({
  id,
  name: id,
  path: `/work/${id}`,
  missing,
  summary: summary(needs),
});
const only = (kind: keyof NeedsYouChoice | null, active_sprint_only = false): NeedsYouChoice => ({
  review: kind === 'review',
  code_reviews: kind === 'code_reviews',
  blocked: kind === 'blocked',
  together: kind === 'together',
  active_sprint_only,
});

describe('what needs you, one rule for every count (ATM-1094, ATM-1411)', () => {
  it.each([
    ['review', 1, 1],
    ['code_reviews', 2, 1],
    ['blocked', 2, 1],
    ['together', 2, 1],
  ] as const)('%s alone: %i of every sprint, %i of the active sprint', (kind, all, sprint) => {
    expect(chosenCount(project('a'), only(kind))).toBe(all);
    expect(chosenCount(project('a'), only(kind, true))).toBe(sprint);
  });

  it('by default every kind of the active sprint: work planned for later, and a review of no task, aren’t counted', () => {
    expect(chosenCount(project('a'), DEFAULT_CHOICE)).toBe(4);
    expect(chosenCount(project('a'), { ...DEFAULT_CHOICE, active_sprint_only: false })).toBe(7);
    expect(chosenCount(project('a'), only(null))).toBe(0);
  });

  it('the items counted, a line each, as a badge lists them', () => {
    expect(chosenLines(project('a'), DEFAULT_CHOICE)).toEqual([
      'CR-1 Review 1',
      'A-1 Task A-1: to review',
      'A-2 Task A-2: a question for you',
      'A-4 Task A-4: to do with you',
    ]);
  });

  it('an older server marks nothing out of the sprint: all it lists counts', () => {
    const old = { needs_you_reviews: [{ ...review(1, true), in_active_sprint: undefined }], needs_you_tasks: [] };
    expect(chosenNeeds(old as never, DEFAULT_CHOICE).reviews).toHaveLength(1);
    expect(chosenNeeds({}, DEFAULT_CHOICE)).toEqual({ reviews: [], tasks: [] });
  });

  it('nothing for a project without a summary, or whose folder is gone', () => {
    expect(chosenCount({ id: 'a', name: 'a', path: '', missing: false, summary: null }, DEFAULT_CHOICE)).toBe(0);
    expect(chosenCount(project('gone', true), DEFAULT_CHOICE)).toBe(0);
    expect(chosenLines(project('gone', true), DEFAULT_CHOICE)).toEqual([]);
  });

  it('the workspace’s total is its projects’ counts added up; none for no projects', () => {
    expect(chosenTotal([project('a'), project('b'), project('c', true)], only('review'))).toBe(2);
    expect(chosenTotal([], DEFAULT_CHOICE)).toBe(0);
  });

  it('the kinds are listed in Settings’ order, one for each switch of the choice', () => {
    expect(NEEDS_YOU_KINDS.map((k) => k.kind)).toEqual(['review', 'code_reviews', 'blocked', 'together']);
  });
});

describe('a kept choice (ATM-1094)', () => {
  it('the default when nothing is kept, or something that isn’t a choice', () => {
    for (const kept of [undefined, null, 'all', 3, [], {}]) expect(knownChoice(kept)).toEqual(DEFAULT_CHOICE);
  });

  it('each part as kept; a malformed or missing part as its default', () => {
    expect(knownChoice({ review: false, together: 'no', active_sprint_only: false, extra: false })).toEqual({
      review: false,
      code_reviews: true,
      blocked: true,
      together: true,
      active_sprint_only: false,
    });
  });
});

describe('a title with its count (ATM-1094)', () => {
  it.each([
    [0, 'ATM - Tasks'],
    [1, '(1) ATM - Tasks'],
    [12, '(12) ATM - Tasks'],
  ])('%i: %s', (count, title) => {
    expect(countedTitle('ATM - Tasks', count)).toBe(title);
  });
});
