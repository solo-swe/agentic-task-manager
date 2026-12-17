import { describe, expect, it } from 'vitest';
import type { ProjectEntry } from '../../src/lib/load';
import {
  chosenCount,
  chosenTotal,
  countedTitle,
  EVERY_KIND,
  knownChoice,
  NEEDS_YOU_KINDS,
  type NeedsYouChoice,
} from '../../src/lib/needs-you-choice';
import { summary } from './summary.helpers';

// Each kind's count is its own power of two, so a sum says which were added: every task's 1, 2, 4, 8, the active
// sprint's 16, 32, 64, 128
const counts = (base: number) => ({
  review: base,
  code_reviews: base * 2,
  blocked_on_user: base * 4,
  together: base * 8,
});
const project = (id: string, scoped = true, missing = false): ProjectEntry => ({
  id,
  name: id,
  path: `/work/${id}`,
  missing,
  summary: summary({
    needs_you: counts(1000),
    ...(scoped ? { needs_you_by_scope: { all: counts(1), active_sprint: counts(16) } } : {}),
  }),
});
const only = (kind: keyof NeedsYouChoice | null, active_sprint_only = false): NeedsYouChoice => ({
  review: kind === 'review',
  code_reviews: kind === 'code_reviews',
  blocked: kind === 'blocked',
  together: kind === 'together',
  active_sprint_only,
});

describe('what Settings counts as needing you (ATM-1094)', () => {
  it.each([
    ['review', 1, 16],
    ['code_reviews', 2, 32],
    ['blocked', 4, 64],
    ['together', 8, 128],
  ] as const)('%s alone: %i of every task, %i of the active sprint', (kind, all, sprint) => {
    expect(chosenCount(project('a'), only(kind))).toBe(all);
    expect(chosenCount(project('a'), only(kind, true))).toBe(sprint);
  });

  it('every kind adds them all up, in the scope chosen; none chosen counts nothing', () => {
    expect(chosenCount(project('a'), EVERY_KIND)).toBe(15);
    expect(chosenCount(project('a'), { ...EVERY_KIND, active_sprint_only: true })).toBe(240);
    expect(chosenCount(project('a'), only(null))).toBe(0);
  });

  it('a server without the scopes: its one count of each kind, in either scope', () => {
    expect(chosenCount(project('old', false), only('blocked'))).toBe(4000);
    expect(chosenCount(project('old', false), only('blocked', true))).toBe(4000);
  });

  it('nothing for a project without a summary, or whose folder is gone', () => {
    expect(chosenCount({ id: 'a', name: 'a', path: '', missing: false, summary: null }, EVERY_KIND)).toBe(0);
    expect(chosenCount(project('gone', true, true), EVERY_KIND)).toBe(0);
  });

  it('the workspace’s total is its projects’ counts added up; none for no projects', () => {
    expect(chosenTotal([project('a'), project('b'), project('c', true, true)], only('review'))).toBe(2);
    expect(chosenTotal([], EVERY_KIND)).toBe(0);
  });

  it('the kinds are listed in Settings’ order, one for each switch of the choice', () => {
    expect(NEEDS_YOU_KINDS.map((k) => k.kind)).toEqual(['review', 'code_reviews', 'blocked', 'together']);
  });
});

describe('a kept choice (ATM-1094)', () => {
  it('every kind of every task when nothing is kept, or something that isn’t a choice', () => {
    for (const kept of [undefined, null, 'all', 3, [], {}]) expect(knownChoice(kept)).toEqual(EVERY_KIND);
  });

  it('each part as kept; a malformed or missing part as its default', () => {
    expect(knownChoice({ review: false, together: 'no', active_sprint_only: true, extra: false })).toEqual({
      review: false,
      code_reviews: true,
      blocked: true,
      together: true,
      active_sprint_only: true,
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
