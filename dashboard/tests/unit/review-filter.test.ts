import { beforeEach, describe, expect, it, vi } from 'vitest';
import { REVIEW_FILTER_KEY, isEmptyQuery, keepFilter, keptFilter, queryFrom } from '../../src/lib/review-filter';
import { NO_QUERY, type ListQuery } from '../../src/lib/reviews/types';

// The reviews list's last filter, kept per project (ATM-604). Storage is prefs' (prefs.test.ts): faked, keeping a copy
// of each value written, as storage does
const fakes = vi.hoisted(() => ({ stored: {} as Record<string, unknown> }));
vi.mock('../../src/lib/prefs', () => ({
  readStored: (key: string) => structuredClone((fakes.stored[key] ?? {}) as Record<string, unknown>),
  writeStored: (key: string, value: unknown) => {
    if (value === null) delete fakes.stored[key];
    else fakes.stored[key] = structuredClone(value);
  },
}));

const query = (more: Partial<ListQuery>): ListQuery => ({ ...NO_QUERY, ...more });

beforeEach(() => {
  fakes.stored = {};
});

describe('the reviews list’s kept filter', () => {
  it('is none for a project with none kept', () => {
    expect(keptFilter('p1')).toEqual(NO_QUERY);
  });

  it('is the filter last chosen, each part of it, but not the search words', () => {
    keepFilter('p1', query({ status: ['open'], q: 'words' }));
    keepFilter(
      'p1',
      query({ status: ['open', 'live'], author: 'hakan', reviewer: 'r', task: 'ATM-1', branch: 'dev', q: 'x' }),
    );
    expect(fakes.stored[REVIEW_FILTER_KEY]).toEqual({
      p1: { status: ['open', 'live'], author: 'hakan', reviewer: 'r', task: 'ATM-1', branch: 'dev' },
    });
    expect(keptFilter('p1')).toEqual(
      query({ status: ['open', 'live'], author: 'hakan', reviewer: 'r', task: 'ATM-1', branch: 'dev' }),
    );
  });

  it('is each project’s own', () => {
    keepFilter('p1', query({ status: ['open'] }));
    keepFilter('p2', query({ status: ['approved'] }));
    expect(keptFilter('p1').status).toEqual(['open']);
    expect(keptFilter('p2').status).toEqual(['approved']);
    expect(keptFilter('p3')).toEqual(NO_QUERY);
  });

  it('is forgotten when cleared, or when only search words are left; the key goes with the last project’s', () => {
    keepFilter('p1', query({ status: ['open'] }));
    keepFilter('p2', query({ task: 'ATM-2' }));
    keepFilter('p1', NO_QUERY);
    expect(keptFilter('p1')).toEqual(NO_QUERY);
    expect(keptFilter('p2').task).toBe('ATM-2');
    keepFilter('p2', query({ q: 'only words' }));
    expect(REVIEW_FILTER_KEY in fakes.stored).toBe(false);
  });

  // ATM-613: open is every review not decided yet, and waiting its own status
  it('keeps open, every review not decided yet, beside a status', () => {
    keepFilter('p1', query({ status: ['open', 'waiting'] }));
    expect(keptFilter('p1').status).toEqual(['open', 'waiting']);
  });

  it('leaves out what was stored that isn’t a filter: unknown statuses, wrong types', () => {
    fakes.stored[REVIEW_FILTER_KEY] = {
      p1: { status: ['open', 'nope', 3], author: 7, task: 'ATM-1' },
      p2: ['open'],
      p3: 'open',
      p4: { status: 'open' },
    };
    expect(keptFilter('p1')).toEqual(query({ status: ['open'], task: 'ATM-1' }));
    expect(keptFilter('p2')).toEqual(NO_QUERY);
    expect(keptFilter('p3')).toEqual(NO_QUERY);
    expect(keptFilter('p4')).toEqual(NO_QUERY);
  });

  it('a filter kept is a copy: changing the query after does not change it', () => {
    const chosen = query({ status: ['open'] });
    keepFilter('p1', chosen);
    chosen.status.push('live');
    expect(keptFilter('p1').status).toEqual(['open']);
  });
});

describe('the list’s query from its address (ATM-697)', () => {
  it('keeps what the address names, a status atm has no name for left out', () => {
    const named = { ...NO_QUERY, status: ['open', 'approved', 'nope'], author: 'a', q: 'w' };
    expect(queryFrom(named)).toEqual(query({ status: ['open', 'approved'], author: 'a', q: 'w' }));
  });
});

describe('isEmptyQuery', () => {
  it.each([
    [NO_QUERY, true],
    [query({ q: 'words' }), false],
    [query({ status: ['open'] }), false],
    [query({ author: 'a' }), false],
    [query({ reviewer: 'r' }), false],
    [query({ task: 'ATM-1' }), false],
    [query({ branch: 'dev' }), false],
  ])('%j: %s', (q, empty) => {
    expect(isEmptyQuery(q)).toBe(empty);
  });
});
